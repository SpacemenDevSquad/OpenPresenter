# 0050 — Videos in library files

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9
- **Builds on:** ADR-0006 (the container), ADR-0008 (library files), ADR-0037 (videos are kept in the media folder)

## Context

The owner asked that exporting a library (`.oplib`) also export the videos its decks use, packed in the file and unpacked again on import, with Brotli to keep the file small.

Stored videos are H.264, which is already compressed: Brotli shrinks such files by only about 1–2%, and on a large video it takes a minute or more per gigabyte. The owner chose to **store the videos as they are**, as pictures already are; the slide data stays Brotli-compressed.

## Decision

- **File format 16.** A library file may hold two more kinds of section:
  - **kind 3, the list of videos**: each video's database record (`StoredMedia`: its name, size, length, file name and state) and its poster, encoded with postcard;
  - **kind 4, one video's bytes**: stored as they are, one section per video, in the order of the list.
- **Written and read a piece at a time.** `save_library` writes the header, the data, the pictures and the list from memory, then copies each video file in. `load_library` reads only the header, data, pictures and list; `LibraryFile::copy_video` copies one video out. A library with gigabytes of video never has to fit in memory.
  - A file whose video sections don't match its list, or that is cut short, is damaged.
  - Writing goes to a temporary file renamed over the target, as before. Copying out goes to a `.partial` file first.
- **Export** packs every video the library's decks use whose file is in the media folder, on a background thread.
- **Import** adds the decks as before. The videos the database doesn't already have (or whose file is gone) are copied into the media folder on a background thread, one at a time. Each is then recorded with its poster, and the output engine is told, so slides using it show it. A video still waiting to be converted when it was exported is converted after import.

## Alternatives considered

- **Brotli over the videos** — about 1–2% smaller, minutes slower per gigabyte; the owner chose to store them as they are.
- **A separate folder of videos next to the `.oplib`** — two things to keep together when sharing; one file is simpler.
- **Reading the whole file into memory** (as before) — fine for slide data and pictures, not for gigabytes of video.

## Consequences

- Format 16: older library files aren't read (no converters before 1.0).
- A library with videos is as large as its videos. Exporting and importing take as long as copying them.
