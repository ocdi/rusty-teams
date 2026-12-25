# Up next in the desktop meeting menu

[Microsoft's quick actions guide](https://support.microsoft.com/en-us/teams/notifications-settings/take-quick-actions-in-microsoft-teams)
and the Windows screenshot in [#1370](https://github.com/danieldaeschle/rusty-teams/issues/1370)
show a taskbar Jump List with three entries under **Up next**. This prototype
covers the meeting section. Linux uses the tray and Ubuntu Dock; macOS uses
the menu bar. The Windows tray keeps its regular commands.

The prototype uses today's local calendar and an active meeting, with at most
three rows. A scheduled time range alone does not establish that anyone has
joined. Selecting a scheduled meeting follows the calendar's normal preview
path. Selecting the active meeting raises its window, including during recovery.
The menu uses the generic Meeting label for an untitled meeting, Meet now or
a sensitive calendar title. Missing sensitivity metadata and unmatched live
meetings also get a generic label. Public titles are visible to the OS. The Jump List
uses a process-specific numeric key instead of a meeting URL. A stale shortcut
cannot start the client or join a replacement meeting.

## Windows check

Build `feature/live-meeting-banner` with `bash scripts/build-windows-native.sh`.
Quit the previous instance, then run `target/release/teams.exe`. The demo
does not publish desktop menus. In a test account with scheduled Teams meetings:

1. Right-click the running app on the **taskbar**. Check the local times and
   titles under **Up next**. Windows policy or disabling recent items in
   Personalization → Start can hide custom Jump List categories.
2. Select a future meeting and check that the preview opens. Cancel it.
3. During a meeting, cover the call window. Select **Now - …** and check that
   the same window comes forward with the same microphone and camera states.
4. Leave and reopen the menu. If the invitation is still in its scheduled
   time range it may still say **Now**, but should open the preview.
   An unscheduled meeting should disappear.

Linux tests cover menu ordering, filtering, keys and activation. The Windows
Jump List module was type-checked separately against the Windows MSVC target.
On December 25, Windows testing confirmed the current meeting appeared and a
newly scheduled meeting appeared shortly afterward. Windows activation and
macOS menu behavior still need verification.

## Linux check

The Linux tray showed the current and upcoming meetings in nested GNOME.
Ubuntu Dock also reads a `com.canonical.dbusmenu` quicklist from the same
session bus connection that publishes the unread badge. Its `launcherAPI.js`
and `appIcons.js` describe the launcher signal and the dynamic menu section.
The menu uses fresh item IDs on refresh. Clicks resolve to the same local
meeting keys as the tray and are rechecked against the current meeting list.

With Ubuntu Dock enabled, right-click the running app's dock icon. In an
isolated GNOME 51 session the dock displayed the heading, two synthetic
meetings and the unread badge. A separate libdbusmenu client verified the
click, badge refresh and removal of all rows. Verify live activation by
selecting an upcoming meeting, cancelling prejoin and returning to a running
meeting. Desktops without quicklist support can still use the tray.
