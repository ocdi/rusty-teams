# Caption diagnostics on the combined test branch

To investigate duplicate rows, compare incoming caption field types, relative
times and parser decisions with transcript updates. The trace is off by default.
It replaces speaker and result IDs with labels that change on each launch.
Live captions, names, original IDs and service payloads stay out of the file.
Timing and speech patterns can still be sensitive. Keep the file private and
delete it after testing.

Quit all running instances first. In PowerShell from the checkout:

```powershell
$trace = Join-Path $env:TEMP "captions-$(New-Guid).jsonl"
$env:RUSTY_TEAMS_CAPTION_TRACE = $trace
try { Start-Process .\target\release\teams.exe }
finally { Remove-Item Env:RUSTY_TEAMS_CAPTION_TRACE }
Get-Content $trace -Wait
```

The destination must be an absolute `.jsonl` path. If it already exists,
the next launch uses `-1.jsonl`, `-2.jsonl`, and so on, up to `-1000.jsonl`.
Allow the app to start
before reading the file. Ctrl+C stops the viewer. Quit the app to stop tracing.
The trace covers the entire process. It stops at 2 MiB and can drop events if
the writer falls behind or the process exits.

Opening a meeting preview also records `prejoin_status` (subscription stage
and whether a live URL was available), `prejoin_roster` (endpoint and attendee
counts) and `prejoin_display` (attendee count and number of available names).
No captions or meeting join are needed to collect these events. A missing
service count appears as `null`, distinct from a reported zero.

`frame` counts the two caption arrays. `item` shows the source, field types,
labels, finality and whether the parser emitted, skipped or deduplicated it.
`decision` shows the transcript row and action. `previous` refers to the most
recent row in transcript order for that speaker in the search window. Text
comparisons against that row help explain unexpected `New` actions.

For a controlled test, set `RUSTY_TEAMS_CAPTION_INSPECT=1` before launch to
show the last 64 parsed updates in the call's transcript panel. This replaces
the normal panel view for the process. It shows speaker names, partial/final
status and quoted text with invisible control characters escaped. Avoid
screen sharing this view. The caption overlay still consolidates rows.
Inspection works without a trace path and never adds text to the trace.
Quit and restart without the variable for the normal panel.

**Copy** beside search copies all matching rows, including those outside the
viewport. Normal rows include speaker names. Inspection rows omit names and
include milliseconds and status. Speech itself can identify people. Review
the excerpt before sharing and remember clipboard history may retain it.

With both inspection and tracing enabled, `#27` in a copied line identifies
the JSONL `decision` event with `"seq":27` from that launch. Sequence numbers
restart on launch and survive filtering. The zero-based `row` and action
also appear in both places. Look for `New` following a partial from the same
speaker. Copy before the relevant updates leave the 64-entry history.

For exact **synthetic** demo text only, set `RUSTY_TEAMS_CAPTION_RAW_DEMO=1`
and `TEAMS_DEMO_CALL=recording` in the process environment and launch with
`--demo` using a new trace path. Only the built-in demo generator writes text.
