# 0055 — Sounds on slides

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 5: audio on its own)
- **Builds on:** ADR-0037 to ADR-0040 (videos: adding, converting, waiting copies), ADR-0042 to ADR-0046 (the Playback window, sound devices)

## Context

The owner asked for sound on its own (walk-in music, sound effects):
- An audio file added to a slide is **converted**, kept in a temporary copy that plays until converting is done, and the copy is deleted once nothing plays it. This is the same way as videos.
- A **new element**, shown as a **small audio icon**: it can be dragged and selected, but **not resized**. It **only shows in the operator** (so they know the slide has sound), never on the live output.

The owner chose: **AAC in `.m4a`** rather than WAV (WAV is about 10 MB a minute, AAC about 1 MB, and sounds the same for this use); the sound **stops when its slide leaves**, like videos; and the **same Playback window** as videos (trim, skips, Loop, volume).

## Decision

- **Model** (file format 17, protocol 20):
  - `Element::Audio(AudioBox)`: where its icon is (`AudioBox::ICON_SIZE`, 96 slide pixels square; resizing a slide's size moves it but keeps its size), which sound, and the playback settings videos have (start, end, skips, Loop, volume).
  - `Element::playback`/`set_playback` and `model::Playback` let the Playback window treat videos and sounds alike.
  - `StoredMedia.kind` (`MediaKind::Video` or `Audio`) goes in the `media` table's existing `kind` column. `media_used` lists sounds too, so they travel in libraries and bundles (ADR-0050, ADR-0052) and their waiting copies are kept while live (ADR-0040).
- **Adding**: + Add Element → Audio, or a dropped `.mp3`, `.m4a`, `.aac`, `.wav`, `.flac`, `.ogg`, `.opus`, `.aif`/`.aiff` or `.wma`.
  - The file is copied into `converting/` and the icon goes on the slide at once.
  - It is converted in the conversions queue with the videos, to **AAC in M4A** with the computer's own encoder (AAC files are only rewritten, without metadata).
  - With conversion off, it is kept as it is. Sounds have no posters.
- **Operator**:
  - The renderer draws the icon (a dark circle with a speaker) only when asked (`set_show_audio`): in the editor, while dragging, and in slide thumbnails, but not in the live preview or on the output.
  - The editor shows no resize handles for it.
  - The sidebar's section is titled AUDIO: the file name and Playback…, without Brightness. The Playback window shows the sound's name instead of a picture.
- **Output**:
  - The drawing thread finds each slide's sounds and their files along with the slide, so the window thread never reads the database.
  - When a slide goes live, its sounds play through Settings → Audio → Audio Output, with the same player as videos, told to decode sound only. They stop when it leaves.
  - The same sound on the next slide carries on (its Loop, trim and volume follow). Sounds move with videos when the device changes or comes and goes (ADR-0046, ADR-0047).

Measured: the test MP3 converted to AAC in 1.6 s on an M1 Pro. On the output, a sound started when its slide went live, carried on into the next slide with it, and stopped on a slide without it.

## Alternatives considered

- **WAV** — no quality question, but ten times the size in the media folder, bundles and library exports.
- **FLAC** — lossless and half WAV's size; still five times AAC for no audible gain.
- **Sounds that keep playing across slides until stopped** — the owner chose to stop with the slide, like videos.

## Consequences

- File format 17 and protocol 20.
- A slide's sound only plays while a display shows the output.
