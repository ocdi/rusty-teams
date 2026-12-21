# Rusty Teams fork status

**2026-12-21 · 2 open upstream PRs.** [Fork `main`](https://github.com/ocdi/rusty-teams/tree/main) includes the local fixes below and [upstream through `21a1c23c`](https://github.com/danieldaeschle/rusty-teams/commit/21a1c23c).

Use `main` to run the combined client. Use the linked **isolated branch** to test or update one upstream PR. Its commit IDs can differ from `main` because fixes are integrated separately. [Live upstream PR list](https://github.com/danieldaeschle/rusty-teams/pulls?q=is%3Apr+author%3Aocdi).

## Open upstream PRs

| Upstream PR | Isolated branch and head revision | What the fork includes |
| --- | --- | --- |
| [#645 **Open**](https://github.com/danieldaeschle/rusty-teams/pull/645) · [Issue #641](https://github.com/danieldaeschle/rusty-teams/issues/641) | [`upstream-pr/prejoin`](https://github.com/ocdi/rusty-teams/tree/upstream-pr/prejoin) · `fb210b1b` | Show attendance and names before joining. Default to muted with three or more others, respect explicit choices, handle delayed counts and clean up the preview before switching meetings. [Design](docs/decisions/ocdi-0007-prejoin-roster-lifetime.md) |
| [#1128 **Open**](https://github.com/danieldaeschle/rusty-teams/pull/1128) · [Issue #260](https://github.com/danieldaeschle/rusty-teams/issues/260) | [`fix/folded-screen-share-260`](https://github.com/ocdi/rusty-teams/tree/fix/folded-screen-share-260) · `e67e72cc` | Preserve negotiated screen positions, avoid duplicate media and track IDs, and limit expansion to 64 extra sections per offer. [Linux rerun requested](https://github.com/danieldaeschle/rusty-teams/pull/1128#issuecomment-7898615862). [Community success report](https://github.com/danieldaeschle/rusty-teams/issues/260#issuecomment-7832119025); exact call sequence and answer count after a reduced offer remain unconfirmed. |

**Local screen-share simulation:** Run `cargo t screen_loopback -- --ignored` manually. [Two local WebRTC peers](crates/calling/src/call/tests/screen_loopback.rs) send H.264 frames through a simulated direct-to-mixer transition, Hold, Resume and a presenter change. The test checks decoded pixels at `VideoHub`. The mixer signaling and roster are synthetic; live Teams behavior and window rendering still need verification.

**Verification still needed:** #645 needs live Windows attendance testing. The [VPN run for #975](https://github.com/danieldaeschle/rusty-teams/pull/975#issuecomment-7825943738) used the combined fork: updates resumed, but no full roster or missed mute was confirmed. Check [replacement answer and timeout races](https://github.com/danieldaeschle/rusty-teams/pull/975#issuecomment-7856731155). For #976, [an earlier fork build](https://github.com/danieldaeschle/rusty-teams/pull/976#issuecomment-7857811984) confirmed remote hold visibility and two-way audio after Resume. Repeat on the rebased revision and verify calendar joins and single-capture cameras.

## Local changes without an open upstream PR

All of these are on fork `main`. A dash means there is no separate branch for the change.

| Fix | Isolated branch | Upstream status | Fork reference |
| --- | --- | --- | --- |
| Keep the notification center’s last command sender on its own thread. A replacement center can otherwise wake a retired GPUI scheduler during parallel layout tests. | [`fix/command-waker-lifetime`](https://github.com/ocdi/rusty-teams/tree/fix/command-waker-lifetime) · `da75620e` | No PR · [Linux failure on #1128](https://github.com/danieldaeschle/rusty-teams/actions/runs/50675208229/job/156368130221) | [Ownership fix and regression tests](https://github.com/ocdi/rusty-teams/commit/219a6741) |
| Bind `teams --toggle-mute` to a desktop shortcut to toggle the active call's microphone without raising Teams or changing system mute. | — | Fork only | [Setup and design](docs/decisions/ocdi-0006-background-mute.md) |
| Complete Slovak translations for nine emoji categories and 16 fork labels. | — | No PR | [ac9bd0c9](https://github.com/ocdi/rusty-teams/commit/ac9bd0c9) |
| Bring the current meeting forward from the tray or a matching Join action. | [Prototype](https://github.com/ocdi/rusty-teams/tree/feature/live-meeting-banner) | Fork only; #1202 covers the banner and Teams list | [Window focus](https://github.com/ocdi/rusty-teams/commit/7a920fef) |
| Play animated custom emoji in messages, reactions, the composer, pickers and Activity. Pause for reduced motion or inactive windows. | — | No PR · follow-up to [#638](https://github.com/danieldaeschle/rusty-teams/pull/638) | [GIF playback](https://github.com/ocdi/rusty-teams/commit/2089f4d7) |
| Channel suggestions include team tags and eligible people, including inherited shared-channel members. Use Graph first, then paged Teams membership and tag cards when scopes are missing. Recover known names by member ID and keep unrelated directory users out. | [prototype/channel-mention-cache](https://github.com/ocdi/rusty-teams/tree/prototype/channel-mention-cache) · `5b113b7e` | [Discussion #1251](https://github.com/danieldaeschle/rusty-teams/discussions/1251) | [Initial picker](https://github.com/ocdi/rusty-teams/commit/879321cb) · [Membership fixes](https://github.com/ocdi/rusty-teams/commit/c78fc65c) |
| Prefetch tags and members when the channel post or reply editor gains focus. Share pending requests, cache successes for five minutes, retry failures after 15 seconds and keep the 150 ms typing delay. | [prototype/channel-mention-cache](https://github.com/ocdi/rusty-teams/tree/prototype/channel-mention-cache) | [Discussion #1251](https://github.com/danieldaeschle/rusty-teams/discussions/1251): focus or channel open | [Focus trigger](https://github.com/ocdi/rusty-teams/commit/ba7d9455) |
| Backspace shortens a person mention to the first word, then removes it. Undo/Redo retain the target, including after images. | [prototype/mention-backspace](https://github.com/ocdi/rusty-teams/tree/prototype/mention-backspace) · `e727563e` | [Discussion #1251](https://github.com/danieldaeschle/rusty-teams/discussions/1251): confirm multi-part names | [Shortening](https://github.com/ocdi/rusty-teams/commit/ce10adb0) · [Undo/Redo](https://github.com/ocdi/rusty-teams/commit/2b4f2138) |
| Update growing caption fragments in place in both the overlay and transcript while retaining timestamps and completed sentences. Needs live verification. | — | No PR | [Captions](https://github.com/ocdi/rusty-teams/commit/20348a2a) |
| Confirm external Activity links before opening. Remember approvals per app, HTTPS origin and Teams entity app ID when present. Manage exceptions in Settings → Notifications. | — | Fork only | [Design](docs/decisions/ocdi-0002-activity-external-links.md) |
| Localize the new Activity, mention and attendance labels in the fork's complete language catalogs. | — | Attendance labels also in [#645](https://github.com/danieldaeschle/rusty-teams/pull/645) | [Translations](https://github.com/ocdi/rusty-teams/commit/78523584) · [Catalog fixes](https://github.com/ocdi/rusty-teams/commit/21f05557) |
| Build an installable Ubuntu amd64 `.deb` on manual request only. | — | Fork only | [Run workflow](https://github.com/ocdi/rusty-teams/actions/workflows/ubuntu-deb.yml) · [Design](docs/decisions/ocdi-0001-ubuntu-packages.md) |

## Landed upstream

| Fix | Isolated branch | Upstream outcome |
| --- | --- | --- |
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

Keep **Allow edits by maintainers** enabled on each upstream PR. Check `maintainerCanModify` on open PRs and fetch the branch before editing so maintainer pushes are preserved.

After integrating a fix or changing a PR, refresh the date, branch revision and status. Move merged work to the last table. Earlier `feat/*` branches are development snapshots; use the PR head listed above for review fixes.

```sh
git fetch upstream main
git merge-base main upstream/main
git diff --stat upstream/main...main
git ls-remote --heads origin
gh pr list -R danieldaeschle/rusty-teams --author ocdi --state all --limit 100 \
  --json number,title,state,url,headRefName,headRefOid,maintainerCanModify
```
