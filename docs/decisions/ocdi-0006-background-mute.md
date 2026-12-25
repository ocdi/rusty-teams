---
status: proposed
date: 2026-12-18
---

# ADR ocdi-0006: Toggle call mute from a desktop shortcut

## Context

Ctrl+Shift+M needs a focused Teams window. The system microphone switch
affects other apps too. A normal second launch raises the main window.

## Decision

Let the desktop own the key binding. `teams --toggle-mute` sends one
background command directly to the selected account's running instance.
It wakes the command handler without requesting window activation and runs
the same mute action as Ctrl+Shift+M.

## Consequences

In GNOME Settings → Keyboard → View and Customize Shortcuts → Custom
Shortcuts, add **Toggle Teams microphone** and choose an unused key combination.
Use `/usr/bin/teams --toggle-mute` for the fork's Ubuntu package, or the
absolute path to your local `teams` binary followed by `--toggle-mute`.
For a named account, use `teams --account work --toggle-mute`.

The command does nothing if Teams is closed or there is no eligible call.
Demo and custom-database instances do not listen for desktop commands.
