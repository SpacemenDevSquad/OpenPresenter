# Contributing to OpenPresenter

Thanks for helping! OpenPresenter is built carefully, one step at a time.

1. **Read [`CLAUDE.md`](CLAUDE.md).** It has the rules every contributor follows, human or AI: code style, testing, docs and workflow.
2. **Check the current phase** in [`development_plan.md`](development_plan.md). Only work on that phase.
3. **Got an idea for later?** Open a feature request. It goes on the **Future** list in [`features.md`](features.md).

## Quick start

Build everything, run the tests, format the code, and lint it, before committing:

```sh
cargo build
cargo test --workspace
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
```

## Pull requests

- Branch from `main` as `phase-N/short-description`.
- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat(output): …`, `fix: …`, `docs: …`).
- Fill in the PR template, including which platforms you tested on.

By contributing, you agree that your contributions are licensed under GPL-3.0-or-later.
