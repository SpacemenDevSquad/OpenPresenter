# Media

Turns the pictures, videos and sounds people add into what OpenPresenter stores: pictures become small WebP files, and videos become H.264 MP4. It also lists cameras and sound devices, and runs the operator's previews. It also starts GStreamer, finds devices and captures displays for the output engine. Besides the output engine, it is the only part that uses GStreamer.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: what is stored and how, and what other crates can use. |
| [`src/gstreamer_setup.rs`](src/gstreamer_setup.rs) | Starts GStreamer with the plugins that come with the installed app, lists and finds devices one list at a time, and names each device. The output engine uses it too. |
| [`src/error.rs`](src/error.rs) | What can go wrong, in words the user can read. |
| [`src/pictures/import.rs`](src/pictures/import.rs) | Adds a picture: turns it the right way up, shrinks it to fit 4K, and stores it as WebP. |
| [`src/pictures/gif.rs`](src/pictures/gif.rs) | Keeps animated GIFs moving, without their extra data. |
| [`src/pictures/svg.rs`](src/pictures/svg.rs) | Rewrites SVG drawings so they look the same on every computer. |
| [`src/pictures/heic/mod.rs`](src/pictures/heic/mod.rs) | Reads iPhone photos (HEIC), with the reader below; on macOS, the system's own is the fallback. |
| [`src/pictures/heic/boxes.rs`](src/pictures/heic/boxes.rs) | Splits a HEIC file into its parts ("boxes") and reads numbers from them. |
| [`src/pictures/heic/container.rs`](src/pictures/heic/container.rs) | Finds the main picture in a HEIC file: its tiles, size, colors and turns. |
| [`src/pictures/heic/decoding.rs`](src/pictures/heic/decoding.rs) | Decodes the tiles with the HEVC decoder that plays videos, and puts them together. |
| [`src/pictures/heic/pixels.rs`](src/pictures/heic/pixels.rs) | Turns decoded tiles into RGB pixels, then turns, flips and crops the picture. |
| [`src/pictures/heic/macos.rs`](src/pictures/heic/macos.rs) | macOS's own HEIC reader (`sips`). |
| [`src/video/mod.rs`](src/video/mod.rs) | How videos are stored, and the list of the files below. |
| [`src/video/add.rs`](src/video/add.rs) | Adds a video or sound: names it by its contents and copies it into the media folder's `videos` or `sounds` folder. |
| [`src/video/probe.rs`](src/video/probe.rs) | Finds out what is in a video or sound file: its size, length and formats. |
| [`src/video/convert.rs`](src/video/convert.rs) | Converts a video or sound that can't be stored as it is. |
| [`src/video/pipelines.rs`](src/video/pipelines.rs) | The GStreamer steps that rewrite or convert a file, and their progress. |
| [`src/video/encoders.rs`](src/video/encoders.rs) | The video and sound encoders to try on each system, best first. |
| [`src/video/max_resolution.rs`](src/video/max_resolution.rs) | The largest a stored video can be, and the size it shrinks to. |
| [`src/video/media_folder.rs`](src/video/media_folder.rs) | Deletes files in the `videos` and `sounds` folders that nothing needs any more. |
| [`src/video/preview/mod.rs`](src/video/preview/mod.rs) | Plays a video in the operator's Playback window. |
| [`src/video/preview/poster.rs`](src/video/preview/poster.rs) | Takes one picture from a video, to show where it isn't playing. |
| [`src/audio/devices.rs`](src/audio/devices.rs) | Lists the sound outputs, and opens the one chosen. |
| [`src/live_input/devices.rs`](src/live_input/devices.rs) | Lists the cameras and sound inputs. |
| [`src/live_input/preview/mod.rs`](src/live_input/preview/mod.rs) | The editor's small preview of a camera, display or sound input. |
| [`src/live_input/preview/pipelines.rs`](src/live_input/preview/pipelines.rs) | The GStreamer steps of that preview, kept small to save power. |
| [`src/live_input/screen_source.rs`](src/live_input/screen_source.rs) | Captures a display, in each system's own way, for the preview and the output engine. |
| [`src/live_input/error.rs`](src/live_input/error.rs) | Why a live input can't open. |
| [`tests/fixtures/`](tests/fixtures/) | Small made-up files that the tests read. |
| `mod.rs` in other folders | Only lists the files in its folder. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `support.rs` holds what several of them share. |
