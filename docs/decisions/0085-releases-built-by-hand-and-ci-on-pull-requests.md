# 0085 — Releases built by hand; CI on pull requests only

- **Status:** Accepted (changes ADR-0084); releases are built on GitHub again since ADR-0097
- **Date:** 2026-11-27
- **Phase:** 12

## Context

The repository stays **private until OpenPresenter is finished**, the owner's decision. Private repositories get a limited number of GitHub Actions minutes, and macOS minutes count ten times (Windows twice). Jobs were refused once the account's limit was reached. ADR-0084's release workflow would have used a full universal macOS build per release on top of CI.

## Decision

- **No release workflow.** The owner builds the installers by hand with the scripts in `packaging/` (ADR-0084) and attaches them to GitHub releases. The README explains how anyone can build them on each system. Locally, the macOS script notarizes with a saved `notarytool` keychain profile (`NOTARY_PROFILE`), or with an Apple ID, app-specific password and team ID.
- **CI runs only on pull requests**, not on pushes to `main` (a pull request has already checked the same code), and not when a pull request changes only documentation (Markdown files, `docs/`, the license, issue and pull-request templates).

## Alternatives considered

- **Keeping the workflow and paying for minutes,** or making the repository public (free minutes): the owner wants it private and the cost down.
- **Running CI only on Linux:** cheaper, but platform problems (macOS display code, Windows paths) would be found later.

## Consequences

- `main` is checked only through pull requests: changes go to `main` by pull request.
- If CI is made a required check for merging, a documentation-only pull request will wait for it forever (it never runs); keep it optional, or merge such pull requests without it.
- Building a release needs a Mac, a Windows PC and a Linux system (or virtual machines).
