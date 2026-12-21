use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use graph::{Tag, User};

use crate::engine::{Conversation, META_USER_ID, SyncEngine};
use crate::error::{Error, Result};
use crate::remote::Remote;

const DIRECTORY_CACHE_TTL: Duration = Duration::from_secs(300);
const DIRECTORY_CACHE_MAX_QUERIES: usize = 64;
const DIRECTORY_MIN_QUERY_CHARS: usize = 2;
const RECENT_SENDERS_SCANNED: usize = 200;
const MENTION_CACHE_TTL: Duration = Duration::from_secs(300);
const MENTION_RETRY: Duration = Duration::from_secs(15);
const GROUP_CHAT_KIND: &str = "group";
pub const EVERYONE_MENTION_TEXT: &str = "Everyone";

// A Teams session can read channels without the separate Graph scopes for
// tags or membership. Keep the usual retry backoff for network errors and 429s.
fn missing_graph_scope(error: &Error) -> bool {
    matches!(
        error,
        Error::Graph(graph::Error::Session(
            session::Error::LoginRequired(_)
                | session::Error::NoFreshToken { .. }
                | session::Error::Api {
                    status: 401 | 403,
                    ..
                }
        ))
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonSource {
    Member,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonCandidate {
    pub user_id: String,
    pub display_name: String,
    pub mail: Option<String>,
    pub job_title: Option<String>,
    pub source: PersonSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MentionCandidate {
    Person(PersonCandidate),
    Channel {
        channel_id: String,
        name: String,
    },
    Team {
        team_id: String,
        name: String,
    },
    Everyone {
        chat_id: String,
    },
    Tag {
        tag_id: String,
        name: String,
        member_count: Option<u32>,
    },
}

impl MentionCandidate {
    /// Whether the name or address holds what was typed after the `@`.
    pub fn matches(&self, query: &str) -> bool {
        match_tier(self, &normalized(query)).is_some_and(|tier| tier < DIRECTORY_MATCH_TIER)
    }

    pub fn display_name(&self) -> &str {
        match self {
            MentionCandidate::Person(person) => &person.display_name,
            MentionCandidate::Channel { name, .. }
            | MentionCandidate::Team { name, .. }
            | MentionCandidate::Tag { name, .. } => name,
            MentionCandidate::Everyone { .. } => EVERYONE_MENTION_TEXT,
        }
    }

    /// Ready to pass to the send, reply and edit calls.
    pub fn to_mention(&self) -> crate::MentionInput {
        match self {
            MentionCandidate::Person(person) => {
                crate::MentionInput::user(&person.user_id, &person.display_name)
            }
            MentionCandidate::Channel { channel_id, name } => {
                crate::MentionInput::channel(channel_id, name)
            }
            MentionCandidate::Team { team_id, name } => crate::MentionInput::team(team_id, name),
            MentionCandidate::Everyone { chat_id } => {
                crate::MentionInput::everyone(chat_id, EVERYONE_MENTION_TEXT)
            }
            MentionCandidate::Tag { tag_id, name, .. } => crate::MentionInput::tag(tag_id, name),
        }
    }
}

#[derive(Default)]
pub(crate) struct MentionCache {
    teams: Lookup<Tag>,
    channels: Lookup<MentionCandidate>,
}

type Lookup<T> = std::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<LookupEntry<T>>>>>;

struct LookupEntry<T> {
    expires: Instant,
    items: Option<Arc<Vec<T>>>,
}

// Adjacent keystrokes can overlap. Share the in-flight request only within its team/channel.
async fn lookup<T>(
    cache: &Lookup<T>,
    key: &str,
    fetch: impl Future<Output = Result<Vec<T>>>,
) -> Result<Option<Arc<Vec<T>>>> {
    let entry = {
        let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.retain(|_, item| {
            Arc::strong_count(item) > 1
                || item
                    .try_lock()
                    .is_ok_and(|item| item.expires > Instant::now())
        });
        cache
            .entry(key.to_owned())
            .or_insert_with(|| {
                Arc::new(tokio::sync::Mutex::new(LookupEntry {
                    expires: Instant::now(),
                    items: None,
                }))
            })
            .clone()
    };
    let mut entry = entry.lock().await;
    if Instant::now() >= entry.expires {
        match fetch.await {
            Ok(items) => {
                entry.items = Some(Arc::new(items));
                entry.expires = Instant::now() + MENTION_CACHE_TTL;
            }
            Err(error) => {
                entry.items = None;
                entry.expires = Instant::now() + MENTION_RETRY;
                return Err(error);
            }
        }
    }
    Ok(entry.items.clone())
}

pub(crate) struct DirectoryCache {
    entries: std::collections::HashMap<String, (Instant, Vec<User>)>,
}

impl DirectoryCache {
    pub(crate) fn new() -> Self {
        DirectoryCache {
            entries: std::collections::HashMap::new(),
        }
    }

    fn get(&self, query: &str) -> Option<Vec<User>> {
        let (stored_at, users) = self.entries.get(query)?;
        (stored_at.elapsed() < DIRECTORY_CACHE_TTL).then(|| users.clone())
    }

    fn put(&mut self, query: &str, users: Vec<User>) {
        if self.entries.len() >= DIRECTORY_CACHE_MAX_QUERIES {
            self.entries
                .retain(|_, (stored_at, _)| stored_at.elapsed() < DIRECTORY_CACHE_TTL);
        }
        if self.entries.len() >= DIRECTORY_CACHE_MAX_QUERIES {
            self.entries.clear();
        }
        self.entries
            .insert(query.to_owned(), (Instant::now(), users));
    }
}

impl<R: Remote> SyncEngine<R> {
    /// Directory search, answers are cached in memory for five minutes per query.
    pub async fn search_people(&self, query: &str) -> Result<Vec<User>> {
        let key = query.trim().to_lowercase();
        if let Some(cached) = self.directory_lock().get(&key) {
            return Ok(cached);
        }
        let users = self.remote.search_people(query).await?;
        self.directory_lock().put(&key, users.clone());
        Ok(users)
    }

    /// The team's tags, cached in memory for five minutes with a short retry after failures.
    pub async fn team_tags(&self, team_id: &str) -> Result<Vec<Tag>> {
        Ok(lookup(
            &self.mention_cache.teams,
            team_id,
            self.load_team_tags(team_id),
        )
        .await?
        .as_deref()
        .cloned()
        .unwrap_or_default())
    }

    async fn load_team_tags(&self, team_id: &str) -> Result<Vec<Tag>> {
        match self.remote.team_tags(team_id).await {
            Err(error) if missing_graph_scope(&error) => {
                let Some(thread) = self.store.team_thread_id(team_id)? else {
                    return Err(error);
                };
                let cards = self.remote.team_tag_cards(&thread).await?;
                if cards.is_empty() {
                    return Ok(Vec::new());
                }
                let tenant = self.my_tenant_id().await?;
                // Channel posts and replies use Graph's composite teamworkTag id.
                Ok(cards
                    .into_iter()
                    .map(|card| Tag {
                        id: STANDARD.encode(format!("{tenant}##{team_id}##{}", card.tag_id)),
                        display_name: card.tag_name,
                        member_count: card.member_count,
                    })
                    .collect())
            }
            result => result,
        }
    }

    /// Channel mentions are scoped to that channel's roster and team tags. Only chats
    /// supplement their local members with organization directory matches.
    pub async fn mention_candidates(
        &self,
        conversation_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MentionCandidate>> {
        let conversation = self.resolve(conversation_id).await?;
        let query = normalized(query);
        let my_user_id = self.store.meta(META_USER_ID)?.unwrap_or_default();
        if let Conversation::Channel { team_id } = &conversation {
            return self
                .channel_candidates(team_id, conversation_id, &query, &my_user_id, limit)
                .await;
        }
        let mut seen: HashSet<String> = HashSet::from([my_user_id]);

        let everyone = ranked(self.everyone_entry(conversation_id)?.into_iter(), &query);
        let mut candidates = ranked(
            self.local_people(conversation_id)?
                .into_iter()
                .filter(|person| seen.insert(person.user_id.clone()))
                .map(MentionCandidate::Person),
            &query,
        );
        // Below the members, like Teams, and never cut off by a long member list.
        candidates.truncate(limit.saturating_sub(everyone.len()));
        candidates.extend(everyone);
        let local_people = candidates
            .iter()
            .filter(|candidate| matches!(candidate, MentionCandidate::Person(_)))
            .count();
        if query.chars().count() >= DIRECTORY_MIN_QUERY_CHARS
            && local_people < limit
            && let Ok(users) = self.search_people(&query).await
        {
            let directory = users
                .into_iter()
                // A typed address names one account; that hit stays whatever it lacks.
                .filter(|user| query.contains('@') || has_mail_address(user))
                .filter(|user| seen.insert(user.id.clone()))
                .map(directory_person)
                .map(MentionCandidate::Person);
            candidates.extend(ranked(directory, &query));
        }
        candidates.truncate(limit);
        Ok(candidates)
    }

    /// Warm the same in-flight lookups used by the picker without ranking
    /// suggestions or scanning messages until the user actually types @.
    pub async fn prefetch_channel_mentions(&self, channel: &str) {
        if let Ok(Some(record)) = self.store.channel(channel) {
            self.channel_mention_sources(&record.team_id, channel).await;
        }
    }

    async fn channel_mention_sources(
        &self,
        team: &str,
        channel: &str,
    ) -> (Vec<Tag>, Option<Arc<Vec<MentionCandidate>>>) {
        let (tags, roster) = tokio::join!(
            self.team_tags(team),
            lookup(&self.mention_cache.channels, channel, async {
                let members = match self.remote.channel_members(team, channel).await {
                    Err(error) if missing_graph_scope(&error) => {
                        // Standard threads may list only subscribers. Only a known
                        // standard channel inherits the full parent team roster.
                        let standard = self.store.channel(channel)?.is_some_and(|record| {
                            record
                                .membership_type
                                .as_deref()
                                .is_some_and(|kind| kind.eq_ignore_ascii_case("standard"))
                        });
                        let parent = if standard {
                            self.store.team_thread_id(team)?
                        } else {
                            None
                        };
                        if let Some(parent) = parent.filter(|id| id != channel)
                            && let Ok(members) = self.remote.channel_roster(&parent).await
                            && !members.is_empty()
                        {
                            members
                        } else {
                            self.remote.channel_roster(channel).await?
                        }
                    }
                    result => result?,
                };
                let had_members = !members.is_empty();
                // A failed profile lookup needn't hide a confirmed member whose
                // name we already know from another conversation.
                let unnamed: Vec<_> = members
                    .iter()
                    .filter(|member| !has_member_name(member))
                    .filter_map(|member| member.user_id.clone())
                    .collect();
                let names = self.store.display_names(&unnamed).unwrap_or_default();
                let people: Vec<_> = members
                    .into_iter()
                    .filter_map(|member| channel_person(member, &names))
                    .collect();
                if had_members && people.is_empty() {
                    return Err(Error::Unsupported("channel roster without names"));
                }
                Ok(people)
            })
        );
        (tags.unwrap_or_default(), roster.ok().flatten())
    }

    async fn channel_candidates(
        &self,
        team: &str,
        channel: &str,
        query: &str,
        me: &str,
        limit: usize,
    ) -> Result<Vec<MentionCandidate>> {
        let (tags, roster) = self.channel_mention_sources(team, channel).await;
        let recent: Vec<_> = self
            .local_people(channel)?
            .into_iter()
            .map(MentionCandidate::Person)
            .collect();
        // Recent authors give us ordering, not membership. Only use them as a fallback offline.
        let order: HashMap<_, _> = recent
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(index, candidate)| {
                let MentionCandidate::Person(person) = candidate else {
                    return None;
                };
                Some((person.user_id.as_str(), index))
            })
            .collect();
        let people = roster.as_deref().unwrap_or(&recent);
        let scope: Vec<_> = self
            .scope_entries(channel, team)?
            .chain(tags.into_iter().map(tag_candidate))
            .collect();
        let mut seen = HashSet::from([me]);
        let mut matches: Vec<_> = people
            .iter()
            .chain(&scope)
            .filter_map(|candidate| {
                let tier = match_tier(candidate, query)?;
                let position = match candidate {
                    MentionCandidate::Person(person) => {
                        if !seen.insert(&person.user_id) {
                            return None;
                        }
                        order
                            .get(person.user_id.as_str())
                            .copied()
                            .unwrap_or(usize::MAX)
                    }
                    _ => usize::MAX,
                };
                let priority = match candidate {
                    MentionCandidate::Tag { name, .. } if !query.is_empty() && tier == 0 => {
                        u8::from(name.to_lowercase() != query)
                    }
                    _ => 2,
                };
                Some(((priority, tier, position), candidate))
            })
            .collect();
        matches.sort_by_key(|(score, _)| *score);
        Ok(matches
            .into_iter()
            .take(limit)
            .map(|(_, candidate)| candidate.clone())
            .collect())
    }

    fn local_people(&self, conversation_id: &str) -> Result<Vec<PersonCandidate>> {
        let member = |user_id: &str, display_name: &str| PersonCandidate {
            user_id: user_id.to_owned(),
            display_name: display_name.to_owned(),
            mail: None,
            job_title: None,
            source: PersonSource::Member,
        };
        if let Some(chat) = self.store.chat(conversation_id)? {
            let mut people: Vec<PersonCandidate> = chat
                .members
                .iter()
                .filter_map(|record| Some(member(record.user_id.as_deref()?, &record.display_name)))
                .collect();
            // The chat list leaves out a member the directory has no profile for, such as a
            // person of another organization. The roster has them, their messages have the name.
            let unlisted = unlisted_ids(
                crate::native::roster_user_ids(conversation_id),
                &chat.members,
            );
            let names = self.store.display_names(&unlisted).unwrap_or_default();
            people.extend(
                unlisted
                    .iter()
                    .filter_map(|user_id| Some(member(user_id, names.get(user_id)?))),
            );
            return Ok(people);
        }
        let mut recent = self
            .store
            .messages(conversation_id, None, RECENT_SENDERS_SCANNED)?;
        recent.reverse();
        Ok(recent
            .iter()
            .filter_map(|record| {
                Some(member(
                    record.sender_id.as_deref()?,
                    record.sender_name.as_deref()?,
                ))
            })
            .collect())
    }

    fn everyone_entry(&self, conversation_id: &str) -> Result<Option<MentionCandidate>> {
        Ok(self
            .store
            .chat(conversation_id)?
            .filter(|chat| chat.kind.eq_ignore_ascii_case(GROUP_CHAT_KIND))
            .map(|chat| MentionCandidate::Everyone { chat_id: chat.id }))
    }

    fn scope_entries(
        &self,
        channel_id: &str,
        team_id: &str,
    ) -> Result<impl Iterator<Item = MentionCandidate> + use<R>> {
        let channel = self
            .store
            .channel(channel_id)?
            .map(|channel| MentionCandidate::Channel {
                channel_id: channel.id,
                name: channel.name,
            });
        let team = self
            .store
            .team(team_id)?
            .map(|team| MentionCandidate::Team {
                team_id: team.id,
                name: team.name,
            });
        Ok(channel.into_iter().chain(team))
    }

    fn directory_lock(&self) -> std::sync::MutexGuard<'_, DirectoryCache> {
        self.directory_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn has_member_name(member: &graph::Member) -> bool {
    member
        .display_name
        .as_deref()
        .is_some_and(|name| !matches!(name.trim(), "" | "?" | store::UNKNOWN_USER_NAME))
}

fn channel_person(
    mut member: graph::Member,
    names: &HashMap<String, String>,
) -> Option<MentionCandidate> {
    if !has_member_name(&member) {
        member.display_name = names.get(member.user_id.as_ref()?).cloned();
    }
    Some(MentionCandidate::Person(PersonCandidate {
        user_id: member.user_id?,
        display_name: member.display_name.filter(|name| !name.trim().is_empty())?,
        mail: member.email,
        job_title: None,
        source: PersonSource::Member,
    }))
}

/// The roster ids that are not among the stored members.
fn unlisted_ids(roster_user_ids: Vec<String>, members: &[store::MemberRecord]) -> Vec<String> {
    roster_user_ids
        .into_iter()
        .filter(|user_id| {
            !members
                .iter()
                .any(|record| record.user_id.as_deref() == Some(user_id))
        })
        .collect()
}

fn tag_candidate(tag: Tag) -> MentionCandidate {
    MentionCandidate::Tag {
        tag_id: tag.id,
        name: tag.display_name,
        member_count: tag.member_count,
    }
}

/// A directory hit without an email address is left out of a name search: a tenant's separate
/// admin account "Ada Example (Admin)" has none, and Teams lists only the person's own account.
fn has_mail_address(user: &User) -> bool {
    user.mail
        .as_deref()
        .is_some_and(|mail| !mail.trim().is_empty())
}

fn directory_person(user: User) -> PersonCandidate {
    PersonCandidate {
        display_name: user
            .display_name
            .or_else(|| user.mail.clone())
            .or(user.user_principal_name)
            .unwrap_or_default(),
        mail: user.mail,
        job_title: user.job_title,
        user_id: user.id,
        source: PersonSource::Directory,
    }
}

/// The directory matched it on a field we do not hold, like the alias "bto"; Teams lists it too.
const DIRECTORY_MATCH_TIER: u8 = 5;

fn normalized(query: &str) -> String {
    query.trim().trim_start_matches('@').trim().to_lowercase()
}

/// Keeps matches only. Best match first, the incoming order breaks ties.
fn ranked(
    candidates: impl Iterator<Item = MentionCandidate>,
    query: &str,
) -> Vec<MentionCandidate> {
    let mut scored: Vec<(u8, MentionCandidate)> = candidates
        .filter_map(|candidate| Some((match_tier(&candidate, query)?, candidate)))
        .collect();
    scored.sort_by_key(|(tier, _)| *tier);
    scored.into_iter().map(|(_, candidate)| candidate).collect()
}

fn match_tier(candidate: &MentionCandidate, query: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(0);
    }
    let name = candidate.display_name().to_lowercase();
    if name.starts_with(query) {
        return Some(0);
    }
    if name
        .split(|character: char| !character.is_alphanumeric())
        .any(|word| word.starts_with(query))
    {
        return Some(1);
    }
    if name.contains(query) {
        return Some(2);
    }
    let MentionCandidate::Person(person) = candidate else {
        return None;
    };
    let mail = person.mail.as_deref().map(str::to_lowercase);
    match mail {
        Some(mail) if mail.starts_with(query) => Some(3),
        Some(mail) if mail.contains(query) => Some(4),
        _ => (person.source == PersonSource::Directory).then_some(DIRECTORY_MATCH_TIER),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(user_id: &str, name: &str, mail: Option<&str>) -> MentionCandidate {
        MentionCandidate::Person(PersonCandidate {
            user_id: user_id.to_owned(),
            display_name: name.to_owned(),
            mail: mail.map(str::to_owned),
            job_title: None,
            source: PersonSource::Member,
        })
    }

    fn names(candidates: Vec<MentionCandidate>) -> Vec<String> {
        candidates
            .iter()
            .map(|candidate| candidate.display_name().to_owned())
            .collect()
    }

    #[test]
    fn roster_ids_missing_from_the_member_list_are_unlisted() {
        let members = [
            store::MemberRecord {
                user_id: Some("user-ada".to_owned()),
                display_name: "Ada Example".to_owned(),
            },
            store::MemberRecord {
                user_id: None,
                display_name: "Guest".to_owned(),
            },
        ];
        let roster = vec!["user-ada".to_owned(), "user-outside".to_owned()];
        assert_eq!(unlisted_ids(roster, &members), ["user-outside"]);
        assert!(unlisted_ids(Vec::new(), &members).is_empty());
    }

    #[test]
    fn prefix_beats_word_start_beats_contains() {
        let ranked = ranked(
            [
                person("1", "Maria Adams", None),
                person("2", "Madame Curie", None),
                person("3", "Ada Example", None),
                person("4", "Nobody", None),
            ]
            .into_iter(),
            "ada",
        );
        assert_eq!(
            names(ranked),
            ["Ada Example", "Maria Adams", "Madame Curie"]
        );
    }

    #[test]
    fn mail_matches_rank_after_name_matches() {
        let ranked = ranked(
            [
                person("1", "Zed", Some("ada@example.com")),
                person("2", "Ada", None),
            ]
            .into_iter(),
            "ada",
        );
        assert_eq!(names(ranked), ["Ada", "Zed"]);
    }

    #[test]
    fn a_directory_hit_on_the_alias_stays_after_the_name_matches() {
        let MentionCandidate::Person(mut alias_hit) = person("1", "Bogdan Example", None) else {
            unreachable!()
        };
        alias_hit.source = PersonSource::Directory;
        let ranked = ranked(
            [
                MentionCandidate::Person(alias_hit),
                person("2", "Bto Member", None),
                person("3", "Nobody", None),
            ]
            .into_iter(),
            "bto",
        );
        assert_eq!(names(ranked), ["Bto Member", "Bogdan Example"]);
    }

    #[test]
    fn empty_query_keeps_the_incoming_order() {
        let ranked = ranked(
            [person("1", "B", None), person("2", "A", None)].into_iter(),
            "",
        );
        assert_eq!(names(ranked), ["B", "A"]);
    }

    #[tokio::test]
    async fn failed_mention_lookup_backs_off_then_retries_independently_of_other_teams() {
        let cache = Lookup::<u32>::default();
        let unavailable = async { Err(crate::Error::Unsupported("tags")) };
        assert!(lookup(&cache, "one", unavailable).await.is_err());
        assert!(
            lookup(&cache, "one", async { panic!("retried too soon") })
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            lookup(&cache, "two", async { Ok(vec![2]) })
                .await
                .unwrap()
                .unwrap()[0],
            2
        );
        let first = cache.lock().unwrap()["one"].clone();
        first.lock().await.expires = Instant::now();
        assert_eq!(
            lookup(&cache, "one", async { Ok(vec![1]) })
                .await
                .unwrap()
                .unwrap()[0],
            1
        );
    }

    #[test]
    fn candidates_convert_to_the_matching_mention() {
        let team = MentionCandidate::Team {
            team_id: "t".to_owned(),
            name: "Squad".to_owned(),
        };
        assert_eq!(team.to_mention(), crate::MentionInput::team("t", "Squad"));
        let everyone = MentionCandidate::Everyone {
            chat_id: "19:g".to_owned(),
        };
        assert_eq!(
            everyone.to_mention(),
            crate::MentionInput::everyone("19:g", "Everyone")
        );
        let tag = MentionCandidate::Tag {
            tag_id: "tag-1".to_owned(),
            name: "Design".to_owned(),
            member_count: Some(3),
        };
        assert_eq!(
            tag.to_mention(),
            crate::MentionInput::tag("tag-1", "Design")
        );
    }

    #[test]
    fn everyone_matches_its_name_like_any_candidate() {
        let everyone = || MentionCandidate::Everyone {
            chat_id: "19:g".to_owned(),
        };
        assert_eq!(ranked([everyone()].into_iter(), "ev").len(), 1);
        assert_eq!(ranked([everyone()].into_iter(), "").len(), 1);
        assert!(ranked([everyone()].into_iter(), "ada").is_empty());
    }

    #[test]
    fn the_directory_cache_expires_and_is_bounded() {
        let mut cache = DirectoryCache::new();
        cache.put("ada", Vec::new());
        assert!(cache.get("ada").is_some());
        assert!(cache.get("bo").is_none());
        for index in 0..DIRECTORY_CACHE_MAX_QUERIES + 1 {
            cache.put(&format!("q{index}"), Vec::new());
        }
        assert!(cache.entries.len() <= DIRECTORY_CACHE_MAX_QUERIES);
    }
}
