use std::time::{Duration, Instant};

const RECENT_WINDOW: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptEntry {
    pub id: String,
    pub speaker: String,
    pub text: String,
    pub offset: Duration,
    pub(crate) user_id: String,
    pub(crate) is_final: bool,
    pub(crate) updated: Instant,
}

impl TranscriptEntry {
    fn same_speaker(&self, other: &Self) -> bool {
        if !self.user_id.is_empty() || !other.user_id.is_empty() {
            self.user_id == other.user_id
        } else {
            self.speaker == other.speaker
        }
    }

    fn extends_partial(&self, next: &Self) -> bool {
        if self.is_final
            || (self.text == next.text && self.id != next.id && !next.is_final)
            || (self.user_id.is_empty()
                && self.speaker == app_base::ui_locale::tr("calls.model.someone"))
            || next.updated.saturating_duration_since(self.updated) >= crate::model::CAPTION_SHOWN
        {
            return false;
        }
        let previous = self
            .text
            .trim_end_matches(|c: char| c.is_ascii_punctuation())
            .to_lowercase();
        !previous.is_empty()
            && next
                .text
                .to_lowercase()
                .strip_prefix(&previous)
                .is_some_and(|tail| {
                    tail.is_empty() || tail.starts_with(|c: char| !c.is_alphanumeric())
                })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Transcript {
    entries: Vec<TranscriptEntry>,
}

impl Transcript {
    /// Return the row so the overlay and transcript update the same utterance.
    pub(crate) fn note(&mut self, mut entry: TranscriptEntry) -> Option<(usize, &TranscriptEntry)> {
        let start = self.entries.len().saturating_sub(RECENT_WINDOW);
        let recent = &self.entries[start..];
        // Without an utterance/result ID the parser falls back to the user ID.
        // That identifies a speaker, not every sentence they will say.
        let known = recent
            .iter()
            .rposition(|old| {
                !entry.id.is_empty()
                    && entry.id != entry.user_id
                    && old.id == entry.id
                    && old.same_speaker(&entry)
            })
            .or_else(|| {
                recent
                    .iter()
                    .rposition(|old| old.same_speaker(&entry))
                    .filter(|&i| recent[i].extends_partial(&entry))
            });
        if let Some(position) = known {
            let row = start + position;
            let existing = &mut self.entries[row];
            if existing.is_final && !entry.is_final {
                return None;
            }
            entry.offset = existing.offset;
            *existing = entry;
            Some((row, existing))
        } else {
            let row = self.entries.len();
            self.entries.push(entry);
            Some((row, &self.entries[row]))
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn filtered(&self, query: &str) -> Vec<&TranscriptEntry> {
        let needle = query.trim().to_lowercase();
        self.entries
            .iter()
            .filter(|entry| {
                needle.is_empty()
                    || entry.text.to_lowercase().contains(&needle)
                    || entry.speaker.to_lowercase().contains(&needle)
            })
            .collect()
    }
}

pub fn clock_label(offset: Duration) -> String {
    let seconds = offset.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, speaker: &str, text: &str, seconds: u64) -> TranscriptEntry {
        TranscriptEntry {
            id: id.into(),
            speaker: speaker.into(),
            text: text.into(),
            offset: Duration::from_secs(seconds),
            user_id: speaker.into(),
            is_final: false,
            updated: Instant::now(),
        }
    }

    fn sample() -> Transcript {
        let mut transcript = Transcript::default();
        transcript.note(entry("a", "Ana Example", "Welcome to the standup", 3));
        transcript.note(entry("b", "Bo Sample", "The build is green", 9));
        transcript.note(entry("c", "Ana Example", "Great, then we ship", 14));
        transcript
    }

    #[test]
    fn entries_keep_the_order_they_first_arrived_in() {
        let transcript = sample();
        let ids: Vec<&str> = transcript
            .filtered("")
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(transcript.filtered("").len(), 3);
    }

    #[test]
    fn a_growing_partial_updates_its_entry_and_keeps_its_time_and_place() {
        let mut transcript = sample();
        transcript.note(entry("b", "Bo Sample", "The build is green again", 20));
        assert_eq!(transcript.filtered("").len(), 3);
        let updated = &transcript.filtered("")[1];
        assert_eq!(updated.text, "The build is green again");
        assert_eq!(updated.offset, Duration::from_secs(9));
    }

    #[test]
    fn an_old_id_far_back_is_a_new_entry() {
        let mut transcript = sample();
        for index in 0..RECENT_WINDOW {
            transcript.note(entry(&format!("x{index}"), "Ana Example", "filler", 30));
        }
        transcript.note(entry("a", "Ana Example", "again", 99));
        assert_eq!(transcript.filtered("").len(), 3 + RECENT_WINDOW + 1);
    }

    #[test]
    fn the_filter_matches_text_and_speaker_ignoring_case() {
        let transcript = sample();
        assert_eq!(transcript.filtered("BUILD").len(), 1);
        assert_eq!(transcript.filtered("ana").len(), 2);
        assert_eq!(transcript.filtered("  ship ").len(), 1);
        assert!(transcript.filtered("nothing like this").is_empty());
        assert_eq!(transcript.filtered("   ").len(), 3);
    }

    #[test]
    fn the_clock_counts_minutes_and_seconds_since_the_call_start() {
        assert_eq!(clock_label(Duration::from_secs(5)), "00:05");
        assert_eq!(clock_label(Duration::from_secs(75)), "01:15");
        assert_eq!(clock_label(Duration::from_secs(4_503)), "75:03");
    }
}
