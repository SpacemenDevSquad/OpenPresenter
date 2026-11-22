# Changelog

All notable changes to OpenPresenter are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/). Each phase in [`development_plan.md`](development_plan.md) ends with a release.

## [Unreleased]

## [0.0.1] — 2026-11-22 — Phase 0: Foundation

### Added
- Cargo workspace with placeholder crates: `protocol`, `model`, `slide-render`, `library`, and the binaries `openpresenter` (operator) and `openpresenter-output`.
- Shared lints, formatting rules and release profile.
- GitHub Actions CI: formatting, clippy and tests on Linux, Windows and macOS; macOS Intel build; rustdoc; license and advisory checks with `cargo-deny`.
- Project docs: `README.md`, `CLAUDE.md`, `features.md`, `development_plan.md`, `CONTRIBUTING.md`.
- Architecture Decision Records with ADR-0001 (technology stack and two-process architecture).
- GPL-3.0 license, issue templates and pull request template.
- Root `CLAUDE.md` that imports `docs/CLAUDE.md`, so AI assistants load the project rules automatically.

### Fixed
- README links to the docs in `docs/` (they pointed at the repository root).
