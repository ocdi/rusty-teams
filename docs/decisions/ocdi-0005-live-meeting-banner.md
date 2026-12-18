---
status: proposed
date: 2026-12-18
---

# ADR ocdi-0005: Show live meeting status without opening prejoin

## Context

Channel meetings can start without an invitation. The prejoin roster is
accurate, but subscribing creates a participant and a callback route.

## Decision

Use the same joinable thread state for the sidebar cameras and banner.
Prefer the selected live channel, then the most recently started live channel,
then a matching calendar occurrence. Keep the channel post ID through Join.
Use participant details only when provided by live state. Open prejoin only
on Join.

For a meeting already joined, show **Back to meeting** in the tray and
on its matching banner. Join on the same meeting also raises its window,
even if it is already visible behind another window. Compare both the
thread and post so a different channel meeting still opens prejoin.
The tray follows the organization hosting the call, including during a
reconnect. A live invitation or a lobby alone does not add the tray item.

## Consequences

The banner can show fewer faces than prejoin. If neither live state nor the
anchored call-start event supplies a start time, elapsed time begins at first
detection. A scheduled post's creation time is not a meeting start.
