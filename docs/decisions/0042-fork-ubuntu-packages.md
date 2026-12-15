---
status: proposed
date: 2026-12-15
---

# ADR 0042: Ubuntu builds for the ocdi fork

## Context

The fork needs installable builds between upstream releases. The release workflow
builds every platform and publishes version tags.

## Decision

On pushes to `ocdi/rusty-teams` main and on manual runs, build just the amd64
deb with the existing Ubuntu 22.04 packaging script. Append `+ocdi.<run>.<attempt>`
to the workspace version so apt can order successive builds. Install the package
on the runner before uploading it as a single GitHub Actions artifact.

## Consequences

Sign in to GitHub, open [Ubuntu .deb](https://github.com/ocdi/rusty-teams/actions/workflows/ubuntu-deb.yml),
and download the `.deb` from a successful run. From the download directory, run
`sudo apt install ./<filename>.deb` with the downloaded filename. Repeat to upgrade.
The artifacts expire under the repository's retention policy. No release tag or
write token is needed.
