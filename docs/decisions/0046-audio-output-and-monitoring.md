# 0046 — Settings → Audio: Audio Output and Audio Monitoring

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 4: choosing the sound device)
- **Builds on:** ADR-0037 (playback), ADR-0042 (the Playback window's preview)

## Context

The owner asked for a **Settings → Audio** page with two dropdowns:
- **Audio Output**: every sound device; slides play their sound through it.
- **Audio Monitoring**: the device the Playback window's preview plays through.

The owner chose: a chosen device that **isn't plugged in plays nothing** (the sound never comes out of the wrong speakers); changing Audio Output while a video plays moves its sound **at once**, even with a moment's stutter.

## Decision

- **Devices** come from GStreamer's device monitor (`Audio/Sink`). Each is saved by an **id that stays the same between runs**: the system's own id where GStreamer gives one (macOS Core Audio `unique-id`, Windows `device.id`, PipeWire/PulseAudio `node.name`/`device.name`), else its name. The operator (`media::audio_devices`) and the output engine (`apps/output/src/audio.rs`) work it out the same way.
- **The operator** saves both choices in `settings` (`audio.output`, `audio.monitor`, each with the device's name, for showing it as "Name (disconnected)" while it isn't plugged in; empty for System Default). The list is made on a background thread when the page opens.
- **`Command::SetAudioOutput { device }`** (**protocol 19**) tells the output engine, after connecting and whenever it changes. The output engine never reads the setting itself: the database is storage, not a channel (ADR-0008).
- **The output engine** keeps the device list up to date on a small thread while a device is chosen. GStreamer takes 40 to 150 ms to list devices, too long for the window thread, so starting a video only looks the device up in that list.
  - A device that isn't plugged in gets a **silent sink** that keeps time, so the picture plays as usual.
  - When the choice changes, or the chosen device is plugged in or out (or fails while playing), a playing video **starts again from where it was** with the new sink: its position, part (trim and skips), Loop and volume carry over. This takes a moment.
- **The Playback window** plays through the Audio Monitoring device (silent if it isn't plugged in), chosen when the window opens. With a device chosen, opening it lists the devices first (40 to 150 ms).
- Also fixed: a jump without an end now always sets GStreamer's stop to the video's end. It used to keep the previous stop, which logged `gst_segment_do_seek: assertion 'start <= stop' failed`.

## Alternatives considered

- **Switching the sound sink inside the running pipeline** (blocking a pad and swapping the sink) — no restart, but the pipeline's clock comes from the sound sink, so swapping it while playing is fragile on every platform. A restart from the same position is simple and reliable.
- **The output engine reading the setting from the database** — the database isn't a channel between the apps (ADR-0008).
- **Falling back to the default output** when the device is missing — the owner chose silence.

## Consequences

- Protocol 19.
- `docs/CLAUDE.md` Rule 3's GStreamer exception also covers listing sound devices in the operator.
- Moving the sound while a video plays costs a moment's stutter.
