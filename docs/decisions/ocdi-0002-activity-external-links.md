---
status: proposed
date: 2026-12-15
---

# ADR ocdi-0002: Ask before opening Activity notifications outside Rusty Teams

## Context

An Activity item can point to a conversation or carry a link to an app such
as Updates. Opening the link may switch to a browser with a different account.

## Decision

Try the native destination first. Ask before following a fallback link and
mark the item read only when the user proceeds. For named apps, allow the
user to remember an HTTPS destination locally, scoped to the app name,
origin and Teams entity app ID when present.

## Consequences

Approving one app does not approve every app hosted by Teams. Users can
remove individual exceptions under Settings > Notifications. Browser
selection still follows ADR 0010.
