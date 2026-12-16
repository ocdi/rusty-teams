---
status: proposed
date: 2026-12-16
---

# One automatic meeting rejoin after media recovery times out

Changing network routes can leave media disconnected even when Teams answers
an ICE restart. A fresh meeting join can still work.

The fork tries one fresh join after an established meeting exhausts the
reconnect window. Use the original meeting target and the regular join path,
which waits for the old call to release its media resources. Start muted with
the camera off, respect no-audio mode and leave saved preferences alone.

This automates the manual Rejoin action. Other participants may see a leave
and a join. A second drop requires manual intervention. Never redial a chat,
override a leave, or compete with another meeting, hold or room move.
