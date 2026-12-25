---
status: proposed
date: 2026-12-15
---

# ADR ocdi-0001: Ubuntu builds for the ocdi fork

## Context

The fork needs installable builds between upstream releases. The release workflow
builds every platform and publishes version tags.

## Decision

Build the amd64 deb only on manual request in `ocdi/rusty-teams` so pushes
can run tests without rebuilding the installer. Use the existing Ubuntu 22.04
packaging script. Append `+ocdi.<run>.<attempt>`
to the workspace version so apt can order successive builds. Install the package
on the runner before uploading it as a single GitHub Actions artifact.

## Consequences

Open [Ubuntu .deb](https://github.com/ocdi/rusty-teams/actions/workflows/ubuntu-deb.yml)
and select **Run workflow**, or run `gh workflow run ubuntu-deb.yml -R ocdi/rusty-teams`.
Download the `.deb` from the successful run. From the download directory, run
`sudo apt install ./<filename>.deb` with the downloaded filename. Repeat to upgrade.
The artifacts expire under the repository's retention policy. No release tag or
write token is needed.
