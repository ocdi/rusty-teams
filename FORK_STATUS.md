# Rusty Teams fork status

**2026-12-26 · One open upstream PR.** [Fork `main`](https://github.com/ocdi/rusty-teams/tree/main) is based on [upstream `26864ffb`](https://github.com/danieldaeschle/rusty-teams/commit/26864ffb). The [previous fork tip](https://github.com/ocdi/rusty-teams/commit/55d2dfde) preserves the state before this sync.

Use `main` to run the combined client. Use the linked **isolated branch** to test or update one upstream PR. Its commit IDs can differ from `main` because fixes are integrated separately. [Live upstream PR list](https://github.com/danieldaeschle/rusty-teams/pulls?q=is%3Apr+author%3Aocdi).

## Open upstream PRs

[See attendees and waiting guests on the live meeting banner · #1755](https://github.com/danieldaeschle/rusty-teams/pull/1755) follows up on [#1118](https://github.com/danieldaeschle/rusty-teams/issues/1118) and [#1202](https://github.com/danieldaeschle/rusty-teams/pull/1202) · [`feature/meeting-banner-attendance`](https://github.com/ocdi/rusty-teams/tree/feature/meeting-banner-attendance) at `015a217f`, based on upstream `17ff8433`. Ready for review with maintainer edits enabled. [Banner design](docs/decisions/ocdi-0005-live-meeting-banner.md).

## Verification

**#1755:** 577 focused tests passed on Ubuntu 26.10. Linux and Windows CI passed on `42e18e0f` without changing the calendar drag test. The latest revision also covers delayed totals after departures and isolates callbacks when the meeting moves. Linux build and demo checks covered both lists and Join → prejoin. Live testing confirmed the guest after admission, the lobby indicator and the avatar from another computer. The observer stayed out of People and the lobby on another account, including on dismissal. The remaining guest after a departure still needs a live retest.

**Banner clock:** 187 focused tests passed. Across two Linux demo captures at 00:07:39 and 00:07:40 only the seconds changed, with identical lobby label placement.

**Lobby:** 394 focused tests passed on Ubuntu 26.10 and the Linux app built. Headless demo checks covered the waiting list and a narrow banner. Check whether Teams supplies the lobby count and guest names before joining locally.

**Joined on another device:** Live testing confirmed the account avatar appears in the banner. Synthetic rosters verified the banner counts this account once across devices and prejoin still counts only others.

**Calendar banner:** 328 focused tests passed on Ubuntu 26.10, including calendar eligibility, channel priority, prejoin handoff from a calendar link and layout checks. Linux build passed. Verify attendance and observer visibility in a live non-channel meeting before proposing an upstream change.

**Channel banner:** 436 focused tests passed on Ubuntu 26.10, plus two targeted Back to meeting checks. The Linux demo showed the same 11 attendees in the banner list and prejoin. Simulated signaling verified one subscription, no media invitation and cancellation after the last receiver closes. Live joins, departures and visibility from a second client still need testing.

On Ubuntu 26.10, the regression returned four instead of three on upstream `6f60d47d`. With #1750, 397 focused tests passed, including delayed departures and joins in either order. On fork `main` based on `26864ffb`, 614 focused tests passed. Both revisions built on Linux and displayed the attendance list in the headless demo. Native Windows and macOS checks remain pending for this revision.

The [maintainer's Windows check](https://github.com/danieldaeschle/rusty-teams/pull/645#issuecomment-8032605039) confirmed three guest names, automatic mute and no ghost participant after cancellation. The preview now follows the service's 409 redirect to the conversation hosting the meeting. Fork diagnostics retain numeric codes only. Manual microphone override and larger meetings still need live verification.

Windows testing confirmed **Up next** showed the current meeting and refreshed to include a newly scheduled meeting.

The [Windows diagnostics branch](https://github.com/ocdi/rusty-teams/tree/test/windows-captions-prejoin) (`25f0d966`) predates the preview redirect fix. Its 435 focused tests passed on Linux. Live Windows testing confirmed seven finalized caption rows from 22 updates on an earlier build. The latest caption fixes still need live verification.

**Local screen-share simulation:** Run `cargo t screen_loopback -- --ignored` manually. [Two local WebRTC peers](crates/calling/src/call/tests/screen_loopback.rs) send H.264 frames through a simulated direct-to-mixer transition, Hold, Resume and a presenter change. The test checks decoded pixels at `VideoHub`. The mixer signaling and roster are synthetic; live Teams behavior and window rendering still need verification.

**Verification still needed:** The [VPN run for #975](https://github.com/danieldaeschle/rusty-teams/pull/975#issuecomment-7825943738) used the combined fork: updates resumed, but no full roster or missed mute was confirmed. Check [replacement answer and timeout races](https://github.com/danieldaeschle/rusty-teams/pull/975#issuecomment-7856731155). For #976, [an earlier fork build](https://github.com/danieldaeschle/rusty-teams/pull/976#issuecomment-7857811984) confirmed remote hold visibility and two-way audio after Resume. Repeat on the rebased revision and verify calendar joins and single-capture cameras.

## Local changes without an open upstream PR

All of these are on fork `main`. A dash means there is no separate branch for the change.

| Fix | Isolated branch | Upstream status | Fork reference |
| --- | --- | --- | --- |
| Preserve hold during media replacement and match the current meeting banner by conversation when the target is missing. | — | Fork only | [Media](crates/calling/src/call/media_ticks.rs) · [Banner](crates/ui/state/src/call/reminder.rs) |
| Use `userDisplayName` when captions omit `displayName`. | — | Fork only | [Captions](crates/calling/src/captions.rs) |
| Show channel tag counts and retain suggestions only for the same growing mention query. | — | Fork only | [Mentions](crates/ui/composer/src/views/composer/mentions.rs) |
| Recheck saved channel profiles and failed lookups before reusing names for this organization. Leave sidebar retries pending. | — | Fork only | [Profile lookup](crates/core/src/native/source.rs) |
| Bind `teams --toggle-mute` to a desktop shortcut to toggle the active call's microphone without raising Teams or changing system mute. | — | Fork only | [Setup and design](docs/decisions/ocdi-0006-background-mute.md) |
| Also show **Up next** in the Linux tray and macOS menu bar. | [Earlier prototype](https://github.com/ocdi/rusty-teams/tree/feature/live-meeting-banner) | Fork only. The taskbar and Dock are in [#1709](https://github.com/danieldaeschle/rusty-teams/pull/1709). | [Behavior and verification](docs/decisions/ocdi-0008-up-next.md) |
| Give repeated custom emoji separate animation state in drafts, jumbo messages and reaction lists. | — | Playback landed via [#1264](https://github.com/danieldaeschle/rusty-teams/pull/1264) and [#1320](https://github.com/danieldaeschle/rusty-teams/pull/1320). No confirmed visual regression. | [GIF playback](https://github.com/ocdi/rusty-teams/commit/2089f4d7) |
| Confirm external Activity links before opening. Remember approvals per app, HTTPS origin and Teams entity app ID when present. Manage exceptions in Settings → Notifications. | — | Fork only | [Design](docs/decisions/ocdi-0002-activity-external-links.md) |
| Build an installable Ubuntu amd64 `.deb` on manual request only. | — | Fork only | [Run workflow](https://github.com/ocdi/rusty-teams/actions/workflows/ubuntu-deb.yml) · [Design](docs/decisions/ocdi-0001-ubuntu-packages.md) |

## Landed upstream

| Fix | Isolated branch | Upstream outcome |
| --- | --- | --- |
| Keep the lower meeting preview count through name edits | [`fix/prejoin-partial-count`](https://github.com/ocdi/rusty-teams/tree/fix/prejoin-partial-count) at `35396b20` | [#1750](https://github.com/danieldaeschle/rusty-teams/pull/1750) merged as `17ff8433`, including the maintainer's lobby admission fix |
| Show Up next on the Windows taskbar and Ubuntu Dock. | [`upstream-pr/up-next`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/up-next) | [#1709](https://github.com/danieldaeschle/rusty-teams/pull/1709) merged as `7b3db0e3` |
| [Show preview attendance and mute by default with three others present](docs/decisions/ocdi-0007-prejoin-roster-lifetime.md) · [Issue #641](https://github.com/danieldaeschle/rusty-teams/issues/641) | [`upstream-pr/prejoin`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/prejoin) · `6dbfe293` | [#645 merged](https://github.com/danieldaeschle/rusty-teams/pull/645) · `c69eb2ce`. [Vietnamese labels added upstream](https://github.com/danieldaeschle/rusty-teams/commit/c360d20b). |
| Keep growing captions on the same overlay and transcript row, retaining timestamps and separate completed sentences. | [`upstream-pr/caption-updates`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/caption-updates) · `451193d5` | [#1589 merged](https://github.com/danieldaeschle/rusty-teams/pull/1589) · `d9f35c0e` |
| Prefetch on editor focus, share requests, debounce for 150 ms and preserve keyboard selection across late answers. Membership changes can take five minutes to appear. Failed or partial results retry after 15 seconds. | [perf/channel-mention-prefetch](https://github.com/ocdi/rusty-teams/tree/perf/channel-mention-prefetch) · `69310a17` | [#1372 merged](https://github.com/danieldaeschle/rusty-teams/pull/1372) · `c56b6e66` |
| Scope channel suggestions to members, team tags and recent bots. Live Teams tag ID fallback verification remains pending. | [fix/channel-mention-membership](https://github.com/ocdi/rusty-teams/tree/fix/channel-mention-membership) · `7dc38d7d` | [#1371 merged](https://github.com/danieldaeschle/rusty-teams/pull/1371) · `19e5990e` |
| Shorten a person’s mention with Backspace while retaining the recipient | [`fix/shorten-person-mention`](https://github.com/ocdi/rusty-teams/tree/fix/shorten-person-mention) · `b3497664` | [#1269 merged](https://github.com/danieldaeschle/rusty-teams/pull/1269) · `8af86ce5`. [#1285](https://github.com/danieldaeschle/rusty-teams/pull/1285) extended name editing. |
| Keep screen sharing visible after switching to a group call. [Windows 11 report on an earlier patch](https://github.com/danieldaeschle/rusty-teams/pull/1128#issuecomment-7902716743) | [`fix/folded-screen-share-260`](https://github.com/ocdi/rusty-teams/tree/fix/folded-screen-share-260) · `6b10b64e` | [#1128 merged](https://github.com/danieldaeschle/rusty-teams/pull/1128) · `ae12a6d2` |
| Keep parallel layout tests from waking each other when replacing the notification center | [`fix/command-waker-lifetime`](https://github.com/ocdi/rusty-teams/tree/fix/command-waker-lifetime) · `da75620e` | [#1268 merged](https://github.com/danieldaeschle/rusty-teams/pull/1268) · `549f9332` |
| Cover camera frames during effects startup and reduce edge halos | [`upstream-pr/camera-backgrounds`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/camera-backgrounds) | [#636 closed](https://github.com/danieldaeschle/rusty-teams/pull/636); landed via [#713 merged](https://github.com/danieldaeschle/rusty-teams/pull/713) |
| Find older channel posts and open replies in their thread | [`upstream-pr/channel-search`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/channel-search) | [#637 merged](https://github.com/danieldaeschle/rusty-teams/pull/637) |
| Organization emoji in reactions, colon shortcuts, edits, tables and Activity previews | [`upstream-pr/custom-emoji`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/custom-emoji) | [#638 merged](https://github.com/danieldaeschle/rusty-teams/pull/638) |
| Prevent duplicate Linux message banners and refresh bundled notifications | `upstream-pr/notifications` · [archived commits](https://github.com/danieldaeschle/rusty-teams/pull/639/commits) | [#639 merged](https://github.com/danieldaeschle/rusty-teams/pull/639) |
| Keep channel meeting chat, replies and drafts on the meeting post | [`upstream-pr/channel-meeting`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/channel-meeting) | [#640 merged](https://github.com/danieldaeschle/rusty-teams/pull/640) |
| Drag Linux pop-out chats by the header | `upstream-pr/pop-out` · [archived commits](https://github.com/danieldaeschle/rusty-teams/pull/752/commits) | [#752 merged](https://github.com/danieldaeschle/rusty-teams/pull/752) |
| Explain missing camera backgrounds while keeping the camera covered | [`upstream-pr/camera-notice`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/camera-notice) | [#753 merged](https://github.com/danieldaeschle/rusty-teams/pull/753) |
| Preserve mention targets when editing channel replies, including beside emoji | [`upstream-pr/reply-mentions`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/reply-mentions) | [#754 merged](https://github.com/danieldaeschle/rusty-teams/pull/754) |
| [Recover callbacks, roster and meeting media after a network change](docs/decisions/ocdi-0003-meeting-media-recovery.md) · [Issue #787](https://github.com/danieldaeschle/rusty-teams/issues/787) | [`fix/meeting-recovery-787`](https://github.com/ocdi/rusty-teams/tree/fix/meeting-recovery-787) · `49e4f028` | [#975 merged](https://github.com/danieldaeschle/rusty-teams/pull/975) · `b5bfca1b` |
| [Switch between two meetings with Hold and Resume](docs/decisions/ocdi-0004-switching-meetings.md) · [Issue #756](https://github.com/danieldaeschle/rusty-teams/issues/756) | [`upstream-pr/meeting-hold`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/meeting-hold) · `0d2d3165` | [#976 merged](https://github.com/danieldaeschle/rusty-teams/pull/976) · `e2ab22b9` |
| [Show live meetings in the Teams list and join from a banner](docs/decisions/ocdi-0005-live-meeting-banner.md) · [Issue #1118](https://github.com/danieldaeschle/rusty-teams/issues/1118) | [`feat/live-meetings-1118`](https://github.com/ocdi/rusty-teams/tree/feat/live-meetings-1118) · `c685cfeb` | [#1202 merged](https://github.com/danieldaeschle/rusty-teams/pull/1202) · `323da34c` |
| Keep newest-first channel feeds anchored when older history loads | [`fix/channel-history-loading`](https://github.com/ocdi/rusty-teams/tree/fix/channel-history-loading) · `ba171397` | [#1203 merged](https://github.com/danieldaeschle/rusty-teams/pull/1203) · `f6b39c07` |
| [Make stale socket reclamation reliable during parallel tests](https://github.com/danieldaeschle/rusty-teams/pull/1203#issuecomment-7857780810) | [`test/stale-socket-reclaim`](https://github.com/ocdi/rusty-teams/tree/test/stale-socket-reclaim) · `b10f7dd3` | [#1204 merged](https://github.com/danieldaeschle/rusty-teams/pull/1204) · `9a2dff91` |

**Separate follow-up:** [#751](https://github.com/danieldaeschle/rusty-teams/issues/751) tracks identifying the parent post when answering an incoming channel meeting ring. It has no open PR. The client does not guess the parent post.

## Updating this page

Keep `main` **zero behind upstream after each sync**, with one commit per remaining fork change. Follow the [fork sync rules](AGENTS.md#keeping-fork-main-clean). In the count below, the first number should be zero and the second should match the fork commits listed by `git log`.

Keep **Allow edits by maintainers** enabled on each upstream PR. Check `maintainerCanModify` on open PRs and fetch the branch before editing so maintainer pushes are preserved.

After integrating a fix or changing a PR, refresh the date, branch revision and status. Move merged work to the last table. Earlier `feat/*` branches are development snapshots; use the PR head listed above for review fixes.

```sh
git fetch upstream main
git rev-list --left-right --count upstream/main...main
git log --oneline upstream/main..main
git diff --stat upstream/main...main
git ls-remote --heads origin
gh pr list -R danieldaeschle/rusty-teams --author ocdi --state all --limit 100 \
  --json number,title,state,url,headRefName,headRefOid,maintainerCanModify
```
