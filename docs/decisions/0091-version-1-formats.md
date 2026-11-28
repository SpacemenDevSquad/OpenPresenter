# 0091 — Version 1 of the database, files and protocol

- **Status:** Accepted
- **Date:** 2026-11-27
- **Phase:** 12

## Context

During the pre-releases every change bumped a version: the database reached schema 22 (with 21 upgrade steps), `.opp`/`.opd`/`.oplib`/`.opb` files format 24 (with fixtures for it), and the protocol version 34. Before 1.0 no old data was converted (ADR-0009). The Phase 12 plan, the owner's decision, starts all three again at version 1 for 1.0, with less code to ship. Nothing has been released publicly, and the owner has deleted their own old files.

## Decision

- **Protocol:** version 1. Both programs always come from the same build; a mismatch is refused as before.
- **Files:** format 1, in the same container (ADR-0006) with the same first bytes. Nothing special is done about pre-release files (the owner's choice): none exist outside the owner's computer. New version-1 fixtures replace the format-24 ones, and are never regenerated.
- **Database:** schema 1, created in one step. Its tables are exactly what the 22 upgrade steps built (checked column by column, with their defaults, keys, indexes and triggers); the upgrade steps and their tests are gone. 1.0 databases carry `PRAGMA application_id = 0x4F505052` ("OPPR"). One without it, but with a schema version, is from a pre-release: `Database::open` refuses it as damaged, and the operator, first thing at startup, renames it to `openpresenter-damaged-<date and time>.db` beside it and starts with an empty library (the owner's choice). The rename is logged.
- **From 1.0 on**, data saved by any released version keeps working: a new file format or schema version comes with code that reads or upgrades the older ones, and new fixtures are added beside the old ones.

## Alternatives considered

- **New first bytes for 1.0 files**, so pre-release files are recognized as such: not needed, as there are none to meet.
- **Deleting a pre-release database**, or refusing it until someone deletes it by hand: the owner chose renaming it, which loses nothing.
- **Also emptying the old video folder** when the database is set aside: it deletes files without asking; videos left over can be removed with Settings → Video → Purge Videos.

## Consequences

- Pre-release files fail to open: `.opp` and the others say a newer version saved them (their format numbers are higher than 1). This is accepted, as none are in circulation.
- The startup check costs one read-only SQLite open (about a millisecond).
- Future format and schema numbers (2, 3, …) reuse numbers pre-release files had; with no pre-release files around, that's harmless.
