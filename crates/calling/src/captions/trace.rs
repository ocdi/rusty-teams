//! Optional local caption diagnostics for the Windows test branch. Never serialize
//! a service payload, a caption, a participant name or an account identifier.
use std::fs::OpenOptions;
use std::hash::{BuildHasher, RandomState};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, mpsc};
use std::time::Instant;

use serde_json::{Value, json};

use super::{CaptionEntry, CaptionIdSource, RECOGNITION_RESULTS, TEXT_TRACKS};

const LIMIT: usize = 2 * 1024 * 1024;
static RAW_DEMO: LazyLock<bool> = LazyLock::new(|| {
    std::env::var_os("RUSTY_TEAMS_CAPTION_RAW_DEMO").is_some_and(|v| v == "1")
        && std::env::args_os().any(|s| s == "--demo")
});
static WRITER: LazyLock<Option<Writer>> = LazyLock::new(|| {
    let path = std::env::var_os("RUSTY_TEAMS_CAPTION_TRACE")?;
    match Writer::start(Path::new(&path)) {
        Ok(writer) => Some(writer),
        Err(error) => {
            eprintln!("Cannot create caption trace: {error}");
            None
        }
    }
});

struct Writer {
    start: Instant,
    output: mpsc::SyncSender<Value>,
}

impl Writer {
    fn start(path: &Path) -> std::io::Result<Self> {
        if !path.is_absolute() || path.extension().is_none_or(|ext| ext != "jsonl") {
            return Err(std::io::Error::other("expected a new absolute .jsonl path"));
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(path)?;
        let (output, input) = mpsc::sync_channel::<Value>(256);
        std::thread::Builder::new()
            .name("caption-trace".into())
            .spawn(move || {
                let mut remaining = LIMIT;
                for event in input {
                    let line = format!("{event}\n");
                    if line.len() > remaining || file.write_all(line.as_bytes()).is_err() {
                        break;
                    }
                    remaining -= line.len();
                }
            })?;
        Ok(Self {
            start: Instant::now(),
            output,
        })
    }

    fn emit(&self, mut event: Value) {
        event["ms"] = json!(self.start.elapsed().as_millis());
        // A slow disk must never stall the media or UI thread.
        let _ = self.output.try_send(event);
    }
}

pub fn enabled() -> bool {
    WRITER.is_some()
}

pub fn start(build: &'static str) {
    if let Some(writer) = WRITER.as_ref() {
        writer.emit(json!({"event":"start", "build":build, "raw_demo":*RAW_DEMO, "limit":LIMIT}));
    }
}

// Ephemeral comparison labels. Never hash speech, and never persist the key.
fn label(kind: &str, id: &str) -> Option<String> {
    static KEY: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    (!id.is_empty()).then(|| format!("{:016x}", KEY.hash_one((kind, id))))
}

fn shape(value: &Value) -> &'static str {
    match value {
        Value::Null => "absent_or_null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(s) if s.trim().is_empty() => "empty",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(super) struct Frame(u64, &'static Writer);

pub(super) fn frame() -> Option<Frame> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    WRITER
        .as_ref()
        .map(|writer| Frame(NEXT.fetch_add(1, Ordering::Relaxed), writer))
}

impl Frame {
    pub(super) fn summary(&self, message: Option<&Value>) {
        let count = |key: &str| message.and_then(|m| m[key].as_array()).map(Vec::len);
        self.1.emit(
            json!({"event":"frame", "frame":self.0, "parsed":message.is_some(),
            "recognitionResults":count(RECOGNITION_RESULTS), "textTracks":count(TEXT_TRACKS)}),
        );
    }

    pub(super) fn item(
        &self,
        key: &'static str,
        index: usize,
        item: &Value,
        entry: Option<&CaptionEntry>,
        keep: bool,
    ) {
        let mut event = item_metadata(item, entry, keep);
        event["frame"] = json!(self.0);
        event["source"] = json!(key);
        event["index"] = json!(index);
        self.1.emit(event);
    }
}

fn item_metadata(item: &Value, entry: Option<&CaptionEntry>, keep: bool) -> Value {
    let id = |field: &str| match &item[field] {
        Value::Number(n) => label("id", &n.to_string()),
        Value::String(s) => label("id", s),
        _ => None,
    };
    json!({
        "event":"item", "result":id("id"), "utterance":id("utteranceId"),
        "speaker":item["userId"].as_str().and_then(|s| label("user", s)),
        "id_type":shape(&item["id"]), "utterance_type":shape(&item["utteranceId"]),
        "user_type":shape(&item["userId"]), "final_type":shape(&item["isFinal"]),
        "final":item["isFinal"].as_bool(), "text_type":shape(&item["text"]),
        "raw_text_type":shape(&item["rawText"]),
        "action":if keep {"emit"} else if entry.is_some() {"duplicate"} else {"skip"}
    })
}

#[derive(Debug)]
pub enum Action {
    New,
    UpdateId,
    UpdateText,
    Superseded,
    LatePartial,
}

pub struct Decision<'a> {
    pub action: Action,
    pub row: Option<usize>,
    pub id: &'a str,
    pub source: CaptionIdSource,
    pub speaker: &'a str,
    pub is_final: Option<bool>,
    pub previous: Option<usize>,
    pub gap_ms: Option<u128>,
    pub identical: bool,
    pub prefix: bool,
    pub matches_final: bool,
}

impl Decision<'_> {
    fn metadata(&self) -> Value {
        json!({"event":"decision", "action":format!("{:?}", self.action),
            "row":self.row, "speaker":label("user", self.speaker),
            "id":label(if self.source == CaptionIdSource::Speaker {"user"} else {"id"}, self.id),
            "source":format!("{:?}",self.source), "final":self.is_final,
            "previous":self.previous, "gap_ms":self.gap_ms, "identical":self.identical,
            "prefix":self.prefix, "matches_final":self.matches_final})
    }

    pub fn record(self) {
        if let Some(writer) = WRITER.as_ref() {
            writer.emit(self.metadata());
        }
    }
}

/// Only accepts compile-time demo strings. No live entry can supply this data.
pub fn demo(line: &'static str, shown: usize) {
    if let Some(writer) = WRITER.as_ref()
        && *RAW_DEMO
    {
        writer.emit(json!({"event":"demo", "text":line.split(' ').take(shown).collect::<Vec<_>>().join(" ")}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_trace_redacts_payload_and_keeps_only_comparison_labels() {
        let item = json!({
            "id":"private-result", "utteranceId":987654321, "userId":"private-user",
            "displayName":"private-name", "text":"private-text\nmore", "rawText":"private-raw",
            "isFinal":"private-invalid", "private-key":"private-other"
        });
        let entry = super::super::entry_from(&item).unwrap();
        let received = item_metadata(&item, Some(&entry), true);
        let decision = Decision {
            action: Action::New,
            row: Some(0),
            id: &entry.id,
            source: entry.id_source,
            speaker: &entry.user_id,
            is_final: entry.is_final,
            previous: None,
            gap_ms: None,
            identical: false,
            prefix: false,
            matches_final: false,
        }
        .metadata();
        assert!(received["utterance"].is_string());
        assert_eq!(received["utterance"], decision["id"]);
        assert_eq!(received["speaker"], decision["speaker"]);
        assert_eq!(received["final_type"], "string");
        assert!(decision["final"].is_null());
        for event in [received, decision] {
            let output = event.to_string();
            assert!(!output.contains("private"));
            assert!(!output.contains("\"987654321\""));
        }
    }

    #[test]
    fn caption_trace_never_overwrites_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trace.jsonl");
        std::fs::write(&path, "keep").unwrap();
        assert!(Writer::start(&path).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "keep");
        assert!(Writer::start(Path::new("relative.jsonl")).is_err());
    }
}
