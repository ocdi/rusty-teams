use std::collections::VecDeque;
use std::time::{Duration, Instant};

use calling::captions::CaptionIdSource;
use calling::captions::trace::{self, Action};

const RECENT_WINDOW: usize = 16;
const INSPECT_LIMIT: usize = 64;
static INSPECT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    std::env::var_os("RUSTY_TEAMS_CAPTION_INSPECT").is_some_and(|value| value == "1")
});

// A final result can capitalize names and sentence starts. Keep word
// boundaries, apostrophes, hyphens and punctuation inside numbers significant.
fn matches_caption_final(partial: &str, final_text: &str) -> bool {
    fn unpunctuated(word: &str) -> &str {
        word.trim_end_matches([',', '.', '?', '!', ':', ';', '…'])
    }
    let mut before = partial.split_whitespace().enumerate().peekable();
    let mut after = final_text.split_whitespace();
    while let Some((index, raw)) = before.next() {
        let Some(final_word) = after.next() else {
            return false;
        };
        let word = unpunctuated(raw);
        let next = unpunctuated(final_word);
        let same = word == next || {
            let mut left = word.chars();
            let mut right = next.chars();
            let (Some(a), Some(b)) = (left.next(), right.next()) else {
                return false;
            };
            a.is_lowercase()
                && b.is_uppercase()
                && a.to_lowercase().eq(b.to_lowercase())
                && left.as_str() == right.as_str()
        };
        if !same {
            // Only the last word may be unfinished. Require matching context
            // before it so a lone "no" never absorbs "nothing".
            return index > 0
                && before.peek().is_none()
                && next
                    .strip_prefix(word)
                    .is_some_and(|tail| completes_word(word, tail));
        }
    }
    after.next().is_none() && partial.chars().any(char::is_alphanumeric)
}

fn completes_word(fragment: &str, tail: &str) -> bool {
    !fragment.is_empty()
        && fragment.chars().all(char::is_alphabetic)
        && tail.starts_with(char::is_alphabetic)
}

// Only the initial letter of a word may change case. Keep the rest exact.
fn word_tail<'a>(word: &str, next: &'a str) -> Option<&'a str> {
    let mut left = word.chars();
    let mut right = next.chars();
    if !left.next()?.to_lowercase().eq(right.next()?.to_lowercase()) {
        return None;
    }
    right.as_str().strip_prefix(left.as_str())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptEntry {
    pub id: String,
    pub(crate) id_source: CaptionIdSource,
    pub speaker: String,
    pub text: String,
    pub offset: Duration,
    pub(crate) user_id: String,
    pub(crate) is_final: Option<bool>,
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
        if self.is_final != Some(false)
            || self.id_source == CaptionIdSource::Utterance
            || self.user_id.is_empty()
            || next.updated.saturating_duration_since(self.updated) >= crate::model::CAPTION_SHOWN
        {
            return false;
        }
        if next.is_final == Some(true) && matches_caption_final(&self.text, &next.text) {
            return true;
        }
        if next.id_source == CaptionIdSource::Utterance {
            return false;
        }
        let results =
            self.id_source == CaptionIdSource::Result && next.id_source == CaptionIdSource::Result;
        if results && next.is_final.is_some() {
            // A temporary capital on the unfinished word can disappear.
            if let Some((context, fragment)) = self.text.rsplit_once(' ')
                && let Some(rest) = next
                    .text
                    .strip_prefix(context)
                    .and_then(|s| s.strip_prefix(' '))
                && word_tail(fragment, rest).is_some_and(|tail| completes_word(fragment, tail))
            {
                return true;
            }
            if next.is_final == Some(true)
                && word_tail(&self.text, &next.text)
                    .is_some_and(|tail| tail.starts_with(char::is_whitespace))
            {
                return true;
            }
        }
        if self.text == next.text && self.id != next.id {
            // A growing phrase can be sent twice under successive result IDs.
            // For a lone fragment require a quick repeat before it grows.
            return results
                && next.is_final == Some(false)
                && (self.text.split_whitespace().nth(1).is_some()
                    || (next.updated.saturating_duration_since(self.updated)
                        < Duration::from_secs(1)
                        && self.text.chars().nth(3).is_some()
                        && self.text.chars().all(char::is_alphabetic)));
        }
        // A partial can run into the next sentence. The final closes only
        // the first sentence; the following result starts with the remainder.
        if results
            && next.is_final == Some(true)
            && let Some(sentence) = next.text.strip_suffix(['.', '!', '?'])
            && sentence.chars().any(char::is_alphanumeric)
            && self
                .text
                .strip_prefix(sentence)
                .is_some_and(|tail| tail.starts_with(char::is_whitespace))
        {
            return true;
        }
        // The final may complete a lone fragment without an intervening
        // partial. In that case require a single word plus punctuation.
        if results
            && self.text.chars().nth(3).is_some()
            && let Some(tail) = word_tail(&self.text, &next.text)
            && completes_word(&self.text, tail)
            && (next.is_final == Some(false)
                || (next.is_final == Some(true)
                    && tail
                        .trim_end_matches(['.', '?', '!', '…'])
                        .chars()
                        .all(char::is_alphabetic)))
        {
            return true;
        }
        next.text.strip_prefix(&self.text).is_some_and(|tail| {
            tail.is_empty()
                || tail.starts_with(char::is_whitespace)
                || tail.starts_with(|c: char| c.is_ascii_punctuation())
                || self
                    .text
                    .rsplit_once(char::is_whitespace)
                    .is_some_and(|(_, fragment)| completes_word(fragment, tail))
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Transcript {
    entries: Vec<TranscriptEntry>,
    // For the live panel only. Never pass this history to the trace writer.
    inspected: VecDeque<(TranscriptEntry, String)>,
    // A delayed result can still carry the ID replaced by the final caption.
    superseded: VecDeque<(String, String, usize)>,
}

impl Transcript {
    fn trace_decision(&mut self, entry: &TranscriptEntry, action: Action, row: Option<usize>) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !*INSPECT && !trace::enabled() {
            return;
        }
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        if *INSPECT {
            self.inspect_entry(entry, seq, &action, row);
        }
        if !trace::enabled() {
            return;
        }
        let previous = self
            .entries
            .iter()
            .enumerate()
            .rev()
            .take(RECENT_WINDOW)
            .find(|(_, old)| old.same_speaker(entry));
        let old = previous.map(|(_, old)| old);
        trace::Decision {
            seq,
            action,
            row,
            id: &entry.id,
            source: entry.id_source,
            speaker: &entry.user_id,
            is_final: entry.is_final,
            previous: previous.map(|(i, _)| i),
            gap_ms: old.map(|old| {
                entry
                    .updated
                    .saturating_duration_since(old.updated)
                    .as_millis()
            }),
            identical: old.is_some_and(|old| old.text == entry.text),
            prefix: old.is_some_and(|old| entry.text.starts_with(&old.text)),
            matches_final: old.is_some_and(|old| matches_caption_final(&old.text, &entry.text)),
            comparison: old
                .filter(|old| {
                    old.is_final == Some(false)
                        && (entry.is_final == Some(true) || !entry.text.starts_with(&old.text))
                })
                .map(|old| trace::Comparison::new(&old.text, &entry.text)),
        }
        .record();
    }

    /// Return the row so the overlay and transcript update the same utterance.
    pub(crate) fn note(&mut self, mut entry: TranscriptEntry) -> Option<(usize, &TranscriptEntry)> {
        let start = self.entries.len().saturating_sub(RECENT_WINDOW);
        let mut prior = None;
        if entry.id_source == CaptionIdSource::Result
            && let Some(index) = self
                .superseded
                .iter()
                .rposition(|(user, id, _)| user == &entry.user_id && id == &entry.id)
        {
            let row = self.superseded[index].2;
            let saved = &self.entries[row];
            if entry.is_final != Some(true)
                || row < start
                || (saved.is_final == Some(true) && {
                    // A later final can add words through a previous ID. Don't
                    // let an identical or shorter replay undo that correction.
                    let stem = entry.text.trim_end_matches(['.', '?', '!', '…']);
                    saved
                        .text
                        .trim_end_matches(['.', '?', '!', '…'])
                        .strip_prefix(stem)
                        .is_some_and(|tail| {
                            tail.is_empty() || tail.starts_with(char::is_whitespace)
                        })
                })
            {
                self.trace_decision(&entry, Action::Superseded, Some(row));
                return None;
            }
            self.superseded.remove(index);
            prior = Some(row - start);
        }
        let recent = &self.entries[start..];
        // Without an utterance/result ID the parser falls back to the user ID.
        // That identifies a speaker, not every sentence they will say.
        let known = prior
            .or_else(|| {
                if entry.id_source == CaptionIdSource::Speaker {
                    return None;
                }
                let matches = recent
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(_, old)| old.id_source == entry.id_source && old.id == entry.id);
                let mut unique = None;
                let mut count = 0;
                for (index, old) in matches {
                    if !entry.user_id.is_empty() && old.same_speaker(&entry) {
                        return Some(index);
                    }
                    count += 1;
                    if entry.user_id.is_empty() || old.user_id.is_empty() {
                        unique = Some(index);
                    }
                }
                unique.filter(|_| count == 1)
            })
            .or_else(|| {
                recent
                    .iter()
                    .rposition(|old| old.same_speaker(&entry))
                    .filter(|&i| recent[i].extends_partial(&entry))
            });
        if let Some(position) = known {
            let row = start + position;
            let existing = &self.entries[row];
            if existing.is_final == Some(true) && entry.is_final != Some(true) {
                self.trace_decision(&entry, Action::LatePartial, Some(row));
                return None;
            }
            let action = if existing.id_source != CaptionIdSource::Speaker
                && existing.id_source == entry.id_source
                && existing.id == entry.id
            {
                Action::UpdateId
            } else {
                Action::UpdateText
            };
            self.trace_decision(&entry, action, Some(row));
            let existing = &mut self.entries[row];
            if existing.id_source == CaptionIdSource::Result
                && (existing.id != entry.id || existing.id_source != entry.id_source)
            {
                if self.superseded.len() == RECENT_WINDOW {
                    self.superseded.pop_front();
                }
                self.superseded
                    .push_back((existing.user_id.clone(), existing.id.clone(), row));
            }
            if entry.user_id.is_empty() && !existing.user_id.is_empty() {
                entry.user_id.clone_from(&existing.user_id);
                entry.speaker.clone_from(&existing.speaker);
            }
            entry.is_final = entry.is_final.or(existing.is_final);
            entry.offset = existing.offset;
            *existing = entry;
            Some((row, existing))
        } else {
            let row = self.entries.len();
            self.trace_decision(&entry, Action::New, Some(row));
            self.entries.push(entry);
            Some((row, &self.entries[row]))
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn filtered(&self, query: &str) -> Vec<&TranscriptEntry> {
        self.entries.iter().filter(Self::matches(query)).collect()
    }

    fn inspect_entry(
        &mut self,
        entry: &TranscriptEntry,
        seq: u64,
        action: &Action,
        row: Option<usize>,
    ) {
        if self.inspected.len() == INSPECT_LIMIT {
            self.inspected.pop_front();
        }
        let mut shown = entry.clone();
        shown.id.clear();
        shown.user_id.clear();
        let row = row.map_or_else(|| "-".to_string(), |i| i.to_string());
        self.inspected
            .push_back((shown, format!("#{seq} row={row} {action:?}")));
    }

    pub fn panel_rows(&self, query: &str) -> Vec<(&TranscriptEntry, String)> {
        if self.inspected.is_empty() {
            return self
                .filtered(query)
                .into_iter()
                .map(|e| (e, e.text.clone()))
                .collect();
        }
        let matches = Self::matches(query);
        self.inspected
            .iter()
            .filter(|(e, _)| matches(&e))
            .map(|(e, label)| {
                let status = match e.is_final {
                    Some(true) => "final",
                    Some(false) => "partial",
                    None => "unknown",
                };
                (e, format!("{label} [{status}] {:?}", e.text))
            })
            .collect()
    }

    pub fn panel_text(&self, query: &str) -> String {
        self.panel_rows(query)
            .into_iter()
            .map(|(entry, text)| {
                let time = clock_label(entry.offset);
                if self.inspected.is_empty() {
                    format!("{time} {}: {text}", entry.speaker)
                } else {
                    // Inspection excerpts often leave the app for troubleshooting.
                    format!("{time}.{:03} {text}", entry.offset.subsec_millis())
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn matches(query: &str) -> impl Fn(&&TranscriptEntry) -> bool {
        let needle = query.trim().to_lowercase();
        move |entry| {
            needle.is_empty()
                || entry.text.to_lowercase().contains(&needle)
                || entry.speaker.to_lowercase().contains(&needle)
        }
    }
}

pub fn clock_label(offset: Duration) -> String {
    let seconds = offset.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_punctuation_preserves_word_boundaries_and_numbers() {
        assert!(matches_caption_final("Sì sì", "Sì, sì!"));
        assert!(matches_caption_final("è vero", "È vero."));
        assert!(matches_caption_final("hello hello", "Hello. Hello."));
        assert!(matches_caption_final("sì sì va bene", "Sì! Sì? Va bene."));
        assert!(!matches_caption_final("visit us", "Visit. US."));
        assert!(matches_caption_final("visit paris", "Visit Paris."));
        assert!(!matches_caption_final("visit paris", "Visit PARIS."));
        assert!(matches_caption_final(
            "yes we need ban",
            "Yes, we need bananas today."
        ));
        assert!(!matches_caption_final("no", "nothing"));
        assert!(!matches_caption_final("buy 10", "buy 100"));
        assert!(!matches_caption_final("buy ban today", "buy bananas today"));
        assert!(!matches_caption_final("visit us", "Visit US."));
        assert!(!matches_caption_final("we're here", "were here."));
        assert!(!matches_caption_final("1,200", "1200"));
        assert!(!matches_caption_final("now here", "nowhere."));
        assert!(!matches_caption_final("go", "go, go."));
    }

    fn entry(id: &str, speaker: &str, text: &str, seconds: u64) -> TranscriptEntry {
        TranscriptEntry {
            id: id.into(),
            id_source: CaptionIdSource::Result,
            speaker: speaker.into(),
            text: text.into(),
            offset: Duration::from_secs(seconds),
            user_id: speaker.into(),
            is_final: Some(false),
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
    fn caption_shortening_requires_a_complete_sentence_and_result_ids() {
        let partial = entry("a", "Ana", "Plan ahead now", 1);
        let mut next = entry("b", "Ana", "Plan.", 2);
        assert!(!partial.extends_partial(&next));
        next.is_final = Some(true);
        for text in ["Plan", "Plan a.", "Plant.", "Plan,"] {
            next.text = text.into();
            assert!(!partial.extends_partial(&next));
        }
        next.text = "Plan.".into();
        next.id_source = CaptionIdSource::Utterance;
        assert!(!partial.extends_partial(&next));
        let mut repeat = entry("b", "Ana", "Plan ahead now", 2);
        repeat.is_final = None;
        assert!(!partial.extends_partial(&repeat));
        let first = entry("a", "Ana", "Plan", 1);
        let mut later = entry("b", "Ana", "Plan", 2);
        later.updated = first.updated + Duration::from_secs(1);
        assert!(!first.extends_partial(&later));
        assert!(!entry("a", "Ana", "no", 1).extends_partial(&entry("b", "Ana", "no", 2)));
        assert!(!entry("a", "Ana", "no", 1).extends_partial(&entry("b", "Ana", "nothing", 2)));
    }

    #[test]
    fn caption_result_needs_a_unique_match_without_speaker() {
        let mut t = Transcript::default();
        t.note(entry("a", "Ana", "Hi", 1));
        let mut done = entry("a", "", "Hi.", 2);
        done.is_final = Some(true);
        assert_eq!(t.note(done.clone()).unwrap().0, 0);
        assert_eq!(t.entries[0].speaker, "Ana");
        t.note(entry("a", "Bo", "Yes", 3));
        assert_eq!(t.note(done).unwrap().0, 2);
    }

    #[test]
    fn caption_result_remembers_explicit_partial() {
        let mut t = Transcript::default();
        t.note(entry("a", "Ana", "Here", 1));
        let mut update = entry("a", "Ana", "Here we", 2);
        update.is_final = None;
        t.note(update);
        let mut done = entry("b", "Ana", "Here we go.", 3);
        done.is_final = Some(true);
        assert_eq!(t.note(done).unwrap().0, 0);
    }

    #[test]
    fn caption_lone_fragment_can_change_case() {
        let first = entry("a", "Ana", "flor", 1);
        let mut next = entry("b", "Ana", "Florence", 2);
        assert!(first.extends_partial(&next));
        next.is_final = Some(true);
        next.text.push('.');
        assert!(first.extends_partial(&next));
    }

    #[test]
    fn caption_fragment_case_can_change_as_it_grows() {
        let partial = entry("a", "Ana", "Read the Mess", 1);
        assert!(partial.extends_partial(&entry("b", "Ana", "Read the messages", 2)));
        assert!(!partial.extends_partial(&entry("b", "Ana", "Read the mistakes", 2)));
        let mut finished = entry("b", "Ana", "Read the messages.", 2);
        finished.is_final = Some(true);
        assert!(partial.extends_partial(&finished));
    }

    #[test]
    fn caption_superseded_result_can_finalize_its_own_row() {
        let mut t = Transcript::default();
        t.note(entry("a", "Ana", "we should", 1));
        t.note(entry("b", "Ana", "we should go", 2));
        t.note(entry("c", "Ana", "Other words", 3));
        let mut done = entry("a", "Ana", "We should go now.", 4);
        done.is_final = Some(true);
        assert_eq!(t.note(done).unwrap().0, 0);
        assert_eq!(t.entries[0].text, "We should go now.");
        assert!(t.note(entry("b", "Ana", "we should go", 5)).is_none());
        let mut longer = entry("b", "Ana", "We should go now please.", 6);
        longer.is_final = Some(true);
        assert_eq!(t.note(longer).unwrap().0, 0);
        let mut replay = entry("a", "Ana", "We should go now.", 7);
        replay.is_final = Some(true);
        assert!(t.note(replay).is_none());
        assert_eq!(t.entries[0].text, "We should go now please.");
    }

    #[test]
    fn caption_utterance_keeps_speaker_when_metadata_changes() {
        let mut t = Transcript::default();
        let mut part = entry("a", "Ana", "hi", 1);
        part.id_source = CaptionIdSource::Utterance;
        let mut anonymous = part.clone();
        anonymous.user_id.clear();
        anonymous.speaker.clear();
        t.note(anonymous.clone());
        t.note(part.clone());
        t.note(anonymous);
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].user_id, "Ana");
        assert_eq!(t.entries[0].speaker, "Ana");
        part.user_id = "Bo".into();
        t.note(part);
        assert_eq!(t.entries.len(), 2);
    }

    #[test]
    fn caption_capitalized_final_can_add_words() {
        let mut done = entry("b", "Ana", "Buongiorno a tutti.", 2);
        done.is_final = Some(true);
        assert!(entry("a", "Ana", "buongiorno", 1).extends_partial(&done));
    }

    #[test]
    fn caption_single_fragment_cannot_absorb_a_different_phrase() {
        let first = entry("a", "Ana", "Plan", 1);
        let mut next = entry("b", "Ana", "Planet earth.", 2);
        next.is_final = Some(true);
        assert!(!first.extends_partial(&next));
        next.text = "Planet.".into();
        next.id_source = CaptionIdSource::Utterance;
        assert!(!first.extends_partial(&next));
        next.id_source = CaptionIdSource::Result;
        next.updated = first.updated + crate::model::CAPTION_SHOWN;
        assert!(!first.extends_partial(&next));
    }

    #[test]
    fn caption_partial_can_finish_a_word_before_the_final_arrives() {
        let mut transcript = Transcript::default();
        transcript.note(entry("a", "Ana", "We need ban", 1));
        transcript.note(entry("b", "Ana", "We need bananas", 2));
        let mut last = entry("c", "Ana", "We need bananas.", 3);
        last.is_final = Some(true);
        transcript.note(last);
        assert_eq!(transcript.entries.len(), 1);
        assert_eq!(transcript.entries[0].text, "We need bananas.");
        assert_eq!(transcript.entries[0].offset, Duration::from_secs(1));
    }

    #[test]
    fn caption_copy_respects_search_order_and_inspection_privacy() {
        let mut transcript = Transcript::default();
        transcript.entries.push(entry("one", "Ana", "First", 2));
        transcript.entries.push(entry("two", "Bo", "Second", 3));
        assert_eq!(
            transcript.panel_text(""),
            "00:02 Ana: First\n00:03 Bo: Second"
        );
        assert_eq!(transcript.panel_text("SECOND"), "00:03 Bo: Second");
        assert!(transcript.panel_text("missing").is_empty());
        let mut item = entry("three", "Ana", "First", 2);
        item.offset += Duration::from_millis(123);
        transcript.inspect_entry(&item, 12, &Action::New, Some(2));
        item.is_final = Some(true);
        item.text = "First.".into();
        transcript.inspect_entry(&item, 13, &Action::UpdateText, Some(2));
        assert_eq!(
            transcript.panel_text("ana"),
            "00:02.123 #12 row=2 New [partial] \"First\"\n00:02.123 #13 row=2 UpdateText [final] \"First.\""
        );
    }

    #[test]
    fn caption_inspection_shows_intermediate_text_only_in_the_panel() {
        let mut transcript = Transcript::default();
        for i in 0..=INSPECT_LIMIT {
            let mut item = entry("one", "Ana", &format!("word {i}"), 1);
            item.is_final = Some(i == INSPECT_LIMIT);
            if !*INSPECT {
                transcript.inspect_entry(&item, i as u64, &Action::UpdateId, Some(0));
            }
            transcript.note(item);
        }
        let rows = transcript.panel_rows("word");
        assert_eq!(rows.len(), INSPECT_LIMIT);
        assert!(rows[0].1.ends_with("[partial] \"word 1\""));
        assert!(rows.last().unwrap().1.ends_with("[final] \"word 64\""));
        assert_eq!(transcript.filtered("").len(), 1);
        assert_eq!(transcript.filtered("")[0].text, "word 64");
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
            let mut completed = entry(&format!("x{index}"), "Ana Example", "filler", 30);
            completed.is_final = Some(true);
            transcript.note(completed);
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
