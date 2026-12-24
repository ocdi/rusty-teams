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
        // A second launch from the same shell inherits the original path.
        // Keep each run separate: event numbers start again at one.
        let mut candidate = path.to_owned();
        let mut suffix = 0;
        let mut file = loop {
            match options.open(&candidate) {
                Err(error)
                    if error.kind() == std::io::ErrorKind::AlreadyExists && suffix < 1000 =>
                {
                    suffix += 1;
                    let mut name = path.file_stem().unwrap().to_owned();
                    name.push(format!("-{suffix}.jsonl"));
                    candidate = path.with_file_name(name);
                }
                result => break result?,
            }
        };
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

pub fn prejoin_status(status: &'static str, live_url: bool) {
    if let Some(writer) = WRITER.as_ref() {
        writer.emit(json!({"event":"prejoin_status", "status":status, "live_url":live_url}));
    }
}

pub fn prejoin_display(count: usize, names: usize) {
    if let Some(writer) = WRITER.as_ref() {
        writer.emit(json!({"event":"prejoin_display", "count":count, "names":names}));
    }
}

pub(crate) fn prejoin_roster(
    body: &Value,
    snapshot: bool,
    attendance: &crate::call::prejoin::Attendance,
) {
    if let Some(writer) = WRITER.as_ref() {
        writer.emit(roster_metadata(
            body,
            snapshot,
            attendance.count,
            attendance.people.len(),
        ));
    }
}

fn roster_metadata(body: &Value, snapshot: bool, count: usize, names: usize) -> Value {
    let counts = &body["participantCounts"];
    let listed = body["participants"].as_object();
    let mut calls = 0;
    let mut waiting = 0;
    let mut preheated = 0;
    for person in listed.into_iter().flat_map(|people| people.values()) {
        for ep in person["endpoints"]
            .as_object()
            .into_iter()
            .flat_map(|eps| eps.values())
        {
            if ep["call"].is_object() {
                if ep["endpointState"]["endpointProperties"]["preheatProperties"] == 1 {
                    preheated += 1;
                } else {
                    calls += 1;
                }
            } else if ep.get("lobby").is_some() {
                waiting += 1;
            }
        }
    }
    json!({"event":"prejoin_roster", "snapshot":snapshot,
        "listed":listed.map(|people| people.len()), "call_endpoints":calls,
        "lobby_endpoints":waiting, "preheated_endpoints":preheated,
        "total":counts["totalParticipants"].as_u64(), "lobby":counts["lobbyParticipants"].as_u64(),
        "preheated":counts["preheatedParticipants"].as_u64(), "count":count, "names":names})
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

// Diagnostic comparisons only. Never use these relaxed checks to merge rows.
pub struct Comparison {
    word_count: std::cmp::Ordering,
    case_only: bool,
    hidden_marks: bool,
    same_words: bool,
    same_letters_digits: bool,
    added_suffix: bool,
}

impl Comparison {
    pub fn new(before: &str, after: &str) -> Self {
        let hidden = |c: char| matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
        let clean = |s: &str| {
            s.chars()
                .filter(|&c| !hidden(c))
                .flat_map(char::to_lowercase)
                .collect::<String>()
        };
        let compact = |s: &str| {
            s.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
        };
        let left = clean(before);
        let right = clean(after);
        let a = compact(&left);
        let b = compact(&right);
        Self {
            word_count: after
                .split_whitespace()
                .count()
                .cmp(&before.split_whitespace().count()),
            case_only: before != after && before.to_lowercase() == after.to_lowercase(),
            hidden_marks: before.chars().chain(after.chars()).any(hidden),
            same_words: left
                .split_whitespace()
                .map(compact)
                .eq(right.split_whitespace().map(compact)),
            same_letters_digits: a == b,
            added_suffix: !a.is_empty() && a != b && b.starts_with(&a),
        }
    }

    fn metadata(&self) -> Value {
        json!({"word_count":format!("{:?}", self.word_count), "case_only":self.case_only,
            "hidden_marks":self.hidden_marks, "same_words":self.same_words,
            "same_letters_digits":self.same_letters_digits, "added_suffix":self.added_suffix})
    }
}

pub struct Decision<'a> {
    pub seq: u64,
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
    pub comparison: Option<Comparison>,
}

impl Decision<'_> {
    fn metadata(&self) -> Value {
        json!({"event":"decision", "seq":self.seq, "action":format!("{:?}", self.action),
            "row":self.row, "speaker":label("user", self.speaker),
            "id":label(if self.source == CaptionIdSource::Speaker {"user"} else {"id"}, self.id),
            "source":format!("{:?}",self.source), "final":self.is_final,
            "previous":self.previous, "gap_ms":self.gap_ms, "identical":self.identical,
            "prefix":self.prefix, "matches_final":self.matches_final,
            "comparison":self.comparison.as_ref().map(Comparison::metadata)})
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
            seq: 42,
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
            comparison: Some(Comparison::new("private", &entry.text)),
        }
        .metadata();
        assert!(received["utterance"].is_string());
        assert_eq!(decision["seq"], 42);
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
    fn caption_trace_distinguishes_final_edits_without_recording_words() {
        let marks = Comparison::new("hello hello", "Hello,\u{200b} hello.");
        assert!(marks.hidden_marks && marks.same_words);
        let case = Comparison::new("hello hello", "Hello Hello");
        assert!(case.case_only && case.same_words && !case.hidden_marks);
        let boundary = Comparison::new("hello hello", "Hello,hello.");
        assert!(boundary.same_letters_digits && !boundary.same_words);
        assert_eq!(boundary.word_count, std::cmp::Ordering::Less);
        let longer = Comparison::new("hello", "Hello, hello.");
        assert!(longer.added_suffix && !longer.same_letters_digits);
        assert!(!longer.metadata().to_string().contains("hello"));
    }

    #[test]
    fn prejoin_trace_only_records_counts() {
        let body = json!({"participantCounts":{"totalParticipants":2,"lobbyParticipants":"private"},
            "participants":{"private-id":{"details":{"displayName":"private-name"},
            "endpoints":{"private-endpoint":{"call":{}}}}}});
        let event = roster_metadata(&body, true, 1, 0);
        assert_eq!(event["call_endpoints"], 1);
        assert_eq!(event["names"], 0);
        assert!(event["lobby"].is_null());
        assert!(!event.to_string().contains("private"));
    }

    #[test]
    fn caption_trace_never_overwrites_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trace.jsonl");
        std::fs::write(&path, "keep").unwrap();
        std::fs::write(dir.path().join("trace-1.jsonl"), "older").unwrap();
        let _writer = Writer::start(&path).unwrap();
        assert!(dir.path().join("trace-2.jsonl").is_file());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("trace-1.jsonl")).unwrap(),
            "older"
        );
        assert_eq!(std::fs::read_to_string(path).unwrap(), "keep");
        assert!(Writer::start(Path::new("relative.jsonl")).is_err());
    }
}
