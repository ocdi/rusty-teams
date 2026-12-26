---
status: proposed
date: 2026-12-18
---

# ADR ocdi-0005: Show live meeting status without opening prejoin

## Context

Channel meetings can start without an invitation. The prejoin roster is
accurate, but subscribing creates a participant and a callback route.

During a live lobby check, the Teams PWA showed a meeting banner in the
meeting chat. Keep the fork's global banner so people can follow the
meeting and see waiting guests while working in another chat.

## Decision

Use the same joinable thread state for the sidebar cameras and banner.
Prefer the selected live channel, then the most recently started live channel,
then a matching calendar occurrence. Keep the channel post ID through Join.
Open prejoin only on Join. For the displayed live channel post or calendar meeting, observe
attendance through its validated conversation URL. A stale URL must never
start a meeting. Use thread details until a roster arrives; an empty roster
clears the faces. Once joined, use the call's present participants and
include the admitted local identity once.

Teams web build `169aca2e04797c31` (channel header modules `976111`,
`348309`, `313376` and `ObservableCallService.observe`) subscribes without
media to the running conversation. Follow that behavior for the banner only.
Show two faces and the remaining count. Opening **In this meeting** from
the faces is a fork enhancement using the prejoin list.

Teams web's channel header in that build (`150633-5d03c7f6879fc5b1.js`)
groups elapsed time with the avatars and Join on the right. Keep a fixed
width for the clock so changing digits do not move the lobby indicator.
Microsoft's [app-wide example](https://support.microsoft.com/en-us/teams/media/live-meeting-join-bar.png)
does not show a timer.

Extend the channel behavior to live, non-channel Teams calendar meetings
on the fork. Use the existing banner window (15 minutes before start to
5 minutes after end) and default meeting anchor (`0` or absent). Only the
displayed meeting gets a subscription. An invitation alone is insufficient.
The Teams web trace covers channel headers; calendar behavior needs live
verification.

Include the signed-in account once when the roster shows a live call on
another device. A subscriber, a lobby entry or a preheated client alone
does not qualify. Keep this separate from prejoin's count of other people,
which drives automatic mute. Live testing confirmed the other device's avatar.

Show **Waiting in lobby** separately for the organizer and for accounts
identified as co-organizers or presenters in the roster. Once connected,
use the call's existing admission permission. Show a count when that is
all the service supplies, and let the user open the list when names are
available. Admission stays in the call window. This fork addition uses
the existing roster subscription. Live testing confirmed the indicator.

`ThreadUpdate` and `NewMessage` trigger a read of the existing chat service
conversation endpoint (`view=msnp24Equivalent`). Look for an active,
unexpired `awareness_conversationLiveState` entry with a join target.
Every 30 seconds, refresh pinned and known live channels and check up to
six more visible channels in the shown organization, including channels
in Favorites and custom folders. Rotate through idle channels to recover
missed events. Use the organization's chat session for these reads and
the home registration for calls. Keep unexpired state
on failed reads. Expiry clears the camera even if no new event arrives.

The banner uses the selected scheme's tinted message surface, accent icon
and primary button. The sidebar camera uses the accent text color.

For a meeting already joined, show **Back to meeting** on its banner.
If live details expire or point to another post, keep the
shortcut with the active call's title alone. Join on the same meeting also raises its window,
even if it is already visible behind another window. Compare both the
thread and post so a different channel meeting still opens prejoin.
The [Up next menu](ocdi-0008-up-next.md) follows the organization hosting
the active call, including during a reconnect. A lobby alone does not
provide a return action.

## Consequences

The roster request creates a signaling participant without opening devices.
Verify from another client that it stays invisible and leaves cleanly.
If neither live state nor the
anchored call-start event supplies a start time, elapsed time begins at first
detection. A scheduled post's creation time is not a meeting start.
