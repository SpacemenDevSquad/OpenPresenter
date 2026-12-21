# 0009 — Pictures and animated GIFs

- **Status:** Accepted

## Decision

**Three stored kinds:** WebP, animated GIF and SVG. Anything else is converted to WebP when added (`crates/media`): lossy at quality 85, or lossless when that is smaller (flat graphics). Pictures are turned upright and shrunk to fit 4K. **All metadata is removed.** SVGs are rewritten by `usvg`, with their text as shapes, so they look the same everywhere. HEIC is read by OpenPresenter itself, and its HEVC tiles are decoded by the `avdec_h265` decoder already bundled for videos, so no picture codec (such as libheif) is added. It is about ten times faster than macOS's `sips`, which stays as the fallback on macOS.

**Stored once, as files**, in the media folder's `images` folder, named by a fingerprint of their bytes (`<fingerprint>.webp`, `.gif` or `.svg`). The database's `images` table keeps each one's kind, size and name. Slides carry only the name; the output engine reads the picture from the folder, so none crosses the protocol. Backups, library moves and restores copy them with the videos. A picture added from a file keeps that file's name (`sunset.jpg`) in the database, to find it again; the first name stays if the same picture comes in again. Files carry pictures without names (a new field would be a new file format), so pictures that come in a playlist, deck or bundle have none. The name goes with the picture.

**Kept until purged**, like videos (0011): a saved playlist may still use one. **Settings → Images** shows the folder's size, opens it, and purges it: a purge deletes the pictures no library deck, prop, theme, screen or video poster uses and that the operator doesn't have open (the playlist, undo history and clipboard count), and any file in the folder that no record names. A slide whose picture is gone shows without it.

**Animated GIFs play** on the output as moving elements (0011), any number on a slide. Copies of one GIF share a player. Frames are kept if they fit in 64 MB, else decoded again each loop. Everywhere else shows the first frame.

## Why not

- **Pictures inside the database:** the first design, which deleted each picture once nothing used it. The owner preferred a folder like the videos', purged by hand, so pictures a saved playlist uses aren't lost when it closes.
- **Purging every picture:** pictures the library uses would vanish from its decks.
- **Lossless WebP only:** photos about three times the size of the JPEG.
- **Bundling libheif:** LGPL C code with patent questions.
- **GIFs through GStreamer:** needs a plugin that isn't always there.

## Watch out

- The fingerprint is a name, not a security check.
- A slide filled by a 4K photo took 190 ms to draw the first time (M1 Pro), so slides are drawn ahead on a background thread.
