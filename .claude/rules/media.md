---
paths:
  - "crates/media/**"
  - "apps/output/**"
  - "packaging/**"
---

# GStreamer

- Using a new element means adding its plugin to `packaging/gstreamer-plugins.txt` (`gst-inspect-1.0 <element>` names it). Without that, developer builds work and the installed app doesn't.
- Listing devices takes 40 to 150 ms. Never do it on the window thread.
- A live video is never switched to its converted file. Wait until its slide leaves the screen.
- If linking fails after Homebrew upgrades GStreamer, the `-sys` crates remember old paths. Clean them in both profiles: `cargo clean -p gstreamer-sys -p gstreamer-base-sys -p gstreamer-app-sys -p gstreamer-video-sys -p gstreamer-audio-sys -p gstreamer-pbutils-sys -p glib-sys -p gobject-sys -p gio-sys`, then again with `--release`.
