# 0097 — Releases built on GitHub, signed after approval

- **Status:** Accepted (replaces "releases built by hand" in ADR-0085; changes who holds the update key, ADR-0092)
- **Date:** 2026-12-15
- **Phase:** 12

## Context

ADR-0085 dropped the release workflow because the repository was private and Actions minutes were limited. It is public now, where GitHub's standard runners are free, and building by hand needs a Mac, a Windows PC and Linux for every release. The owner wants GitHub to build all four installers, `SHA256SUMS.txt`, `latest.json` and `latest.json.minisig`.

Making `latest.json.minisig` there means GitHub holds the update key. ADR-0092 kept it only with the owner, so that taking over the repository wasn't enough to push an update to installed copies.

## Decision

- **`.github/workflows/release.yml`** runs the same `packaging/` scripts as by hand. A pushed `v*` tag builds the four installers in parallel, then signs and drafts the release. Started by hand, it only builds the installers, to try them.
- **Two environments hold the secrets**, usable only from `main` and `v*` tags, so never from a pull request or another branch:
  - `macos-signing`: the Apple certificate and notarizing details.
  - `release`: the update key and its password. **The owner must approve each run** before the job starts (the owner's choice).
- **The release is a draft** with everything attached and the changelog's entry as its notes (the owner's choice). The website and update checks see it only once the owner publishes it. Running a tag again replaces its draft; a published release is never touched.
- **As little as possible near the keys:** only GitHub's own actions, no restored build cache (another workflow could have written to it), read-only permissions except for the last job, and keys written to files only while used.
- **A tag without the Apple certificate fails** instead of making an unsigned release.
- **`make-update.py`** can take the password from `OPENPRESENTER_UPDATE_KEY_PASSWORD`, and checks each signature against the app's public key, and that it is Ed25519. minisign 2.0 (December 2026) makes SLH-DSA keys by default, which the app can't read; `-E` makes the kind it can.

## Alternatives considered

- **The update key stays on the owner's Mac:** safest, but a manual step for each release.
- **Signing with no approval:** anyone able to push a tag could ship an update.
- **Publishing straight away:** no chance to try the installers first.

## Consequences

- The update key is now as safe as the owner's GitHub account: two-factor sign-in matters, and an approval shouldn't be given to a run the owner didn't start.
- Building by hand still works, with the same scripts.
- Windows and Linux installers are still unsigned.
- The workflow can only be tried on GitHub; its scripts and shell steps were checked locally.
