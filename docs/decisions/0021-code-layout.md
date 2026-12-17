# 0021 — How the code is laid out

- **Status:** Accepted

## Decision

**No file is longer than 400 lines.** Every line counts, comments and blank ones too. It holds for Rust, tests and `.slint` files.

CI checks this rule and the one about tests with `.github/scripts/check-layout.py`.

**Folders follow what the code does.** Sound is in `audio/`, the Macros tab in `macros/`. Folder and file names should be enough to find something; comments explain why, not where.

**Tests are never in the same file as code.** Each crate and app keeps them in its own `tests/unit/`, in the same folders as `src/`. The source file has only the line that includes them:

```rust
#[cfg(test)]
#[path = "../tests/unit/settings.rs"]
mod tests;
```

**Every crate and app has a `README.md`** that says what it is and what each file does, in a sentence or two. It changes in the same commit as the files.

| Where | What its README has |
|---|---|
| `crates/*` | A short paragraph about the crate, then one table of its files |
| `apps/*` | A title and one sentence about the app; a table of the files directly in `src/`; then a section for each folder, with a short paragraph and a table of its files |

**The window's state is in one Slint global per feature** (`Show`, `Library`, `Editor`…), so a screen and its state sit together and `app.slint` only puts the screens in place.

## Why not

- **Ordinary Cargo tests in `tests/`:** they see only what is public. Much would have to be made public just to be tested, and the two apps, being programs, couldn't be tested that way at all.
- **Tests beside the code**, as Rust projects usually do: the owner wants a source file to hold only what runs.

## Watch out

- A `.rs` file directly in `tests/` is built as a test program of its own. Included tests go in `tests/unit/`.
- `#[path]` counts from the folder of the file it is written in.
- In Slint, a `changed` handler can't watch another global's property directly. Bind a property of the component to it and watch that.
- Slint ignores `transform-rotation` set on a component's own root. Set it where the component is used.
- A part of the window that takes a click has to hand the keys back (`focus-keys`), or the show's keys stop working. `apps/operator/tests/unit/ui/keys.rs` checks this.
