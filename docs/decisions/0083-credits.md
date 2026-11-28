# 0083 — Credits in Settings

- **Status:** Accepted
- **Date:** 2026-11-27
- **Phase:** 12

## Context

The owner wants a **Credits** part of Settings, below Hotkeys, listing the packages OpenPresenter is built with and links to their home pages. OpenPresenter uses about 45 libraries directly and around 550 Rust packages in all. The owner chose to list **only the main ones**.

## Decision

- **Settings → Credits** (a third sidebar part after Configuration, Connections and Hotkeys) lists, under headings (Foundations; Slides and pictures; Files and imports; The app; Fonts), each project OpenPresenter uses directly: its name, what OpenPresenter uses it for (a font's designer), its license, and a link to its home page that opens in the browser when clicked. Clicking is the only time OpenPresenter opens a web page; it makes no network calls itself.
- The list is plain data in the operator (`apps/operator/src/credits.rs`), with licenses as Cargo's metadata states them. Libraries used only in tests or the build are left out. It includes the components that aren't Rust crates: GStreamer, SQLite, the ProPresenter 7 format definitions (greyshirtguy/ProPresenter7-Proto) and the bundled fonts.

## Alternatives considered

- **Every package (about 550), generated from `Cargo.lock`:** complete, and it would carry every license notice, but long; the owner chose the main ones. The packages' license texts ship with the apps through packaging instead (Phase 12).
- **A text file in the app folder:** not where people look.

## Consequences

- When a dependency is added or removed, `credits.rs` is updated with it (CLAUDE.md: "Dependencies").
