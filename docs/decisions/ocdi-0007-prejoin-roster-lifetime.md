---
status: proposed
date: 2026-12-15
---

# ADR ocdi-0007: Tie the meeting preview roster to the pending join

## Context

Teams can send a roster before a media call. We could hand that subscription
to call setup or give the preview its own subscription.

## Decision

Keep the roster participant and callback route separate from call setup.
When the [meeting banner](ocdi-0005-live-meeting-banner.md) already observes
the same target and conversation URL and has received a roster, prejoin
takes a receiver before the banner disappears. Otherwise prejoin starts
its own observation to preserve the explicit Join fallback. Closing,
replacing or confirming the preview drops its receiver. The engine leaves
the roster-only conversation when the last receiver closes.

## Consequences

Join now can proceed even if the preview request is slow or fails. A late
update cannot reach another meeting. Joining costs an extra subscription
because call setup still obtains its own controller and callbacks.
