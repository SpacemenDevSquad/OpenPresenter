# 0006 — The `.opp` presentation file format

- **Status:** Accepted
- **Date:** 2026-11-22
- **Phase:** 3

## Context

The project owner wants OpenPresenter's own file type for presentations:

- **One self-contained file per presentation** (for example a Sunday service), not a central database. Copying or emailing the file must bring everything along. A song library may come later, or not at all.
- **As small as possible**, to make sharing easy, even if opening takes slightly longer.
- Slides will later carry styling, **images and whole videos**, so the format must handle large binary data well.

The owner chose the extension `.opp`, Brotli compression and a compact binary encoding (`postcard`).

## Decision

A small container: a fixed header, a section table, then the sections' bytes. All numbers are little-endian.

```
offset  size  field
0       8     magic: the bytes "OPENPRES"
8       2     format version (u16) — 1 for this ADR
10      2     number of sections, N (u16)
12      24×N  section table, one entry per section:
                kind      u16   what the section holds
                encoding  u16   0 = stored as-is, 1 = Brotli
                reserved  u32   must be 0
                offset    u64   where the section's bytes start in the file
                length    u64   number of bytes in the file
…             section bytes
```

### Version 1

- One section kind: **1 = presentation**, the `model::Presentation` value encoded with `postcard`, then Brotli-compressed at the highest quality (11) with a 16 MB window (`lgwin` 24).
- A version 1 file has exactly one presentation section.
- Readers refuse a newer format version, an unknown section kind, a non-zero reserved field, or a section that runs past the end of the file, with a clear message.
- Files are written to a temporary file and then renamed, so a crash never leaves half a file.

### Growing the format

- **Images and video** become their own sections, stored as-is (`encoding = 0`), because they are already compressed: Brotli would make them slower, not smaller. The presentation data refers to them by section. Because each section has an offset, a player can read a video straight from the file without loading or decompressing the whole thing.
- `postcard` stores no field names, so **any change to `Presentation`, `Item` or `Slide` changes the file format.** Such a change bumps the format version and adds conversion code that reads the older versions. `crates/model` says so in its docs.

### Where it lives

A new crate, `crates/presentation-file`, reads and writes `.opp` files and imports plain-text slides. It depends on `model`, `postcard` and `brotli`, and does no UI. Only the operator uses it.

## Alternatives considered

| Option | Why not |
|---|---|
| ZIP container | Standard, but ZIP has no Brotli, the `zip` crate is heavy, and we'd use few of its features. |
| A single Brotli stream for everything | A video would have to be decompressed and held in memory just to open the file. |
| JSON inside the compression | 20–40% larger after compression. The owner prefers smallest. |
| XZ or Zstandard | XZ opens slower; Zstandard needs a C compiler. Brotli is pure Rust and compresses text about as well. |
| One file per song plus a library database (the original Phase 4 plan) | The owner wants self-contained presentations; a library may come later. |

## Consequences

- `.opp` files are not readable by hand. Debugging means writing a small tool or a test.
- Changing the model types requires a format version bump and a converter. That's deliberate friction, so files from older versions keep opening.
- Opening a file decompresses the presentation section in memory. Text-only presentations are kilobytes, so this takes microseconds.
- New section kinds need a new format version, because version 1 readers refuse kinds they don't know.
