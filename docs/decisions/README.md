# Architecture Decision Records

An ADR is a short note that records one important decision: what we chose, why, and what we gave up. They let future contributors (and future AI assistants) understand *why* the code looks the way it does.

## When to write one

Write an ADR when you:
- add a major dependency
- design or change a file format or the protocol
- change the architecture
- add a platform-specific workaround

## How

1. Copy [`0000-template.md`](0000-template.md) to `NNNN-short-title.md` using the next number.
2. Fill it in and add it to the index below in the same change.
3. Never rewrite an accepted ADR. If a decision changes, write a new ADR and mark the old one **Superseded by NNNN**.

## Index

| # | Title | Status |
|---|---|---|
| [0001](0001-technology-stack-and-architecture.md) | Technology stack and two-process architecture | Accepted (oldest macOS changed by 0089) |
| [0002](0002-phase-1-text-rendering-and-output.md) | Phase 1 text rendering and output engine | Accepted; font rules changed by 0009 |
| [0003](0003-macos-output-window-above-menu-bar.md) | macOS: output window above the menu bar instead of system fullscreen | Accepted |
| [0004](0004-display-assignment-and-hotplug.md) | Display assignment, config file and hotplug | Accepted; parts changed by 0007 and 0008 |
| [0005](0005-protocol-and-operator.md) | Protocol, local socket and the operator app | Accepted; parts changed by 0007 |
| [0006](0006-opp-presentation-file-format.md) | The `.opp` presentation file format | Accepted |
| [0007](0007-safe-display-adding.md) | Safe display adding: trial period, red ring and a ✕ | Accepted |
| [0008](0008-local-database-and-library.md) | One local database for the library, displays and settings | Accepted |
| [0009](0009-slide-editor-text-boxes-and-fonts.md) | Slide editor: text boxes, slide sizes and fonts | Accepted; parts changed by 0010 |
| [0010](0010-slide-elements-rectangles-and-colors.md) | Slide elements, rectangles, Autosize and colors | Accepted |
| [0011](0011-dividers-undo-and-clipboard.md) | Playlist dividers, undo/redo and copy/paste | Accepted |
| [0012](0012-songs-are-decks.md) | Songs are called decks | Accepted |
| [0013](0013-deck-settings-and-multiple-selection.md) | Deck settings, deck defaults and selecting several elements | Accepted |
| [0014](0014-menu-bar-and-macos-window-menu.md) | The menu bar and the macOS Window menu | Accepted |
| [0015](0015-slide-labels.md) | Slide labels and colors (sections) | Accepted |
| [0016](0016-propresenter-import.md) | ProPresenter 7 import, song details and dropping files | Accepted (text-only import superseded by 0017) |
| [0017](0017-styled-text-and-faithful-import.md) | Styled parts of text, vertical alignment and a faithful ProPresenter import | Accepted |
| [0018](0018-typing-on-styled-text.md) | Typing on the styled text, and styling selected characters | Accepted |
| [0019](0019-disabled-slides.md) | Disabled slides | Accepted |
| [0020](0020-deck-files.md) | Deck files (.opd) | Accepted |
| [0021](0021-shared-fonts-folder.md) | One shared fonts folder | Accepted |
| [0022](0022-song-aware-text-import.md) | A song-aware text import (SongSelect lyrics) | Accepted (the Lines per slide setting is replaced by themes in 0027) |
| [0023](0023-images.md) | Pictures: three stored kinds, kept in the database, cleaned up | Accepted |
| [0024](0024-props.md) | Props: one-slide overlays edited in a Props tab, kept in the database | Accepted (the tab is renamed Overlays, and props share a type with themes, in 0025) |
| [0025](0025-themes-and-the-overlays-tab.md) | Themes, made like props, and the Overlays tab | Accepted |
| [0026](0026-theme-import-box.md) | A theme's import box, and importing songs with a theme | Accepted (refined by 0027) |
| [0027](0027-theme-lines-and-import-preview.md) | The theme decides the lines; a locked import box; a previewed theme choice | Accepted |
| [0028](0028-autosize-limits-and-copying-designs.md) | Autosize limits, one import box when pasting, and copying props and themes | Accepted |
| [0029](0029-apply-theme-and-select-all.md) | Applying a theme to slides, and Select All | Accepted |
| [0030](0030-powerpoint-import.md) | PowerPoint import: one picture per slide, drawn by PowerPoint or LibreOffice | Accepted (the app can be chosen: 0031) |
| [0031](0031-powerpoint-engine-setting.md) | Choosing the app that draws PowerPoint slides | Accepted |
| [0032](0032-powerpoint-sandbox-and-importing-window.md) | PowerPoint's sandbox on macOS, and an Importing window with Cancel | Accepted |
| [0033](0033-only-installed-powerpoint-apps.md) | Only an installed app can be chosen to draw PowerPoint slides | Accepted |
| [0034](0034-screens.md) | Screens: designs in the Overlays tab, chosen per display | Accepted (what they show: 0035) |
| [0035](0035-what-a-screen-shows.md) | What a screen shows: Hide slide, slide text in text boxes, class names | Accepted (the Text field is now Content: 0036) |
| [0036](0036-screen-fade-time.md) | A screen's own fade time | Accepted |
| [0037](0037-video-and-audio-files.md) | Video and audio: H.264 MP4, a media folder, GStreamer in both apps | Accepted |
| [0038](0038-converting-videos.md) | Converting videos in the background, and the output status | Accepted (naming and finding videos replaced by 0039) |
| [0039](0039-videos-play-while-converting.md) | Videos play while they convert; a setting to turn conversion off | Accepted (no live switch: 0040) |
| [0040](0040-video-safety-and-the-video-folder.md) | No switch on screen, tidy after a crash, and managing the video folder by hand | Accepted |
| [0041](0041-video-brightness-and-messages.md) | Video brightness, "Video File Missing", and conversion speed | Accepted |
| [0042](0042-trimming-videos.md) | Trimming videos: start and end times, and a preview in the operator | Accepted (window changed: 0043) |
| [0043](0043-the-playback-window.md) | The Playback window: Loop moves in, the preview plays only the trimmed part | Accepted |
| [0044](0044-video-skips-posters-and-names.md) | Skip sections, video posters and video names | Accepted |
| [0045](0045-video-volume-and-play-sign.md) | Video volume, and the play sign on posters | Accepted |
| [0046](0046-audio-output-and-monitoring.md) | Settings → Audio: Audio Output and Audio Monitoring | Accepted |
| [0047](0047-settings-pages-and-devices-coming-back.md) | Settings in two categories; noticing sound devices coming back | Accepted |
| [0048](0048-max-imported-video-resolution.md) | A maximum resolution for imported videos | Accepted |
| [0049](0049-autosaving.md) | Autosaving | Accepted |
| [0050](0050-videos-in-library-files.md) | Videos in library files | Accepted |
| [0051](0051-recent-files.md) | Recent files, and reopening the last file | Accepted |
| [0052](0052-playlist-bundles.md) | Playlist bundles (`.opb`) | Accepted |
| [0053](0053-many-moving-elements-per-slide.md) | Any number of videos (and other moving elements) on a slide | Accepted |
| [0054](0054-animated-gifs-play.md) | Animated GIFs play on the output | Accepted |
| [0055](0055-sounds-on-slides.md) | Sounds on slides | Accepted (stored like pictures: 0056) |
| [0056](0056-sounds-stored-like-pictures.md) | Sounds are stored like pictures; a bigger sound icon | Accepted |
| [0057](0057-dropping-files-into-show-slides.md) | Dropping pictures, videos and sounds into a slide of the Show grid | Accepted |
| [0058](0058-snapping-in-the-editor.md) | Snapping in the slide editor | Accepted |
| [0059](0059-reflow-editor.md) | The Reflow editor | Accepted |
| [0060](0060-rotating-elements.md) | Rotating elements | Accepted |
| [0061](0061-triangles-stars-and-hearts.md) | Triangles, stars and hearts | Accepted |
| [0062](0062-element-list.md) | The slide's element list | Accepted |
| [0063](0063-hiding-elements.md) | Hiding elements | Accepted |
| [0064](0064-macros-tab-and-block-canvas.md) | The Macros tab and its block canvas | Accepted |
| [0065](0065-saving-macros.md) | Saving macros, and moving around the Macros canvas | Accepted |
| [0066](0066-selecting-blocks.md) | Selecting blocks, and panning with the right button | Accepted |
| [0067](0067-macro-symbols-and-pinning.md) | Macro symbols, and pinned macros in the Show tab | Accepted |
| [0068](0068-running-macros.md) | Running macros, and the first real blocks | Accepted |
| [0069](0069-props-on-screen-and-macro-control.md) | Props on screen, and macros that start and end macros | Accepted |
| [0070](0070-deck-screen-and-class-blocks.md) | Deck, screen and class blocks | Accepted |
| [0071](0071-variables-conditions-and-if-blocks.md) | Variables, "is" conditions, and if blocks | Accepted |
| [0072](0072-macro-undo-and-screen-hidden-kinds.md) | Undo on the Macros tab, and choosing what a screen hides | Accepted |
| [0073](0073-live-video.md) | Live Video: a camera or capture card on a slide | Accepted (changed by 0076) |
| [0074](0074-hotkeys.md) | Hotkeys that run macros | Accepted |
| [0075](0075-command-keys.md) | Command keys the user can change, and a Hotkeys page | Accepted |
| [0076](0076-live-input.md) | Live Input: a camera, a sound input or a display | Accepted (changes 0073) |
| [0077](0077-cropping.md) | Cropping pictures, videos and live pictures | Accepted |
| [0078](0078-live-inputs-kept-open.md) | Live inputs are kept open while the playlist uses them | Accepted |
| [0079](0079-live-input-previews.md) | A small preview of a Live Input in the editor | Accepted |
| [0080](0080-audio-volumes.md) | Volumes for Audio Output and Audio Monitoring | Accepted |
| [0081](0081-audio-macro-blocks.md) | Audio blocks in macros | Accepted |
| [0082](0082-timers.md) | Timers in macros | Accepted |
| [0083](0083-credits.md) | Credits in Settings | Accepted |
| [0084](0084-packaging-and-releases.md) | Packaging and release builds | Accepted (changed by 0085, 0086) |
| [0085](0085-releases-built-by-hand-and-ci-on-pull-requests.md) | Releases built by hand; CI on pull requests only | Accepted (changes 0084) |
| [0086](0086-separate-apple-silicon-and-intel-apps.md) | Separate Apple Silicon and Intel apps | Accepted (changes 0084) |
| [0087](0087-disk-image-look.md) | How the macOS disk image looks | Accepted (changed by 0088) |
| [0088](0088-dmgbuild-2-and-lzma-disk-images.md) | dmgbuild 2 and LZMA disk images | Accepted (changes 0087) |
| [0089](0089-macos-10-15-minimum.md) | macOS 10.15 is the oldest supported | Accepted (changes 0001) |
| [0090](0090-log-files-and-crash-logs.md) | Log files and crash logs | Accepted |
| [0091](0091-version-1-formats.md) | Version 1 of the database, files and protocol | Accepted |
| [0092](0092-update-checks.md) | Update checks, signed by the developer | Accepted (installing: 0094) |
| [0093](0093-version-from-the-build.md) | The app's version comes from the build | Accepted |
| [0094](0094-installing-updates.md) | Installing updates | Accepted |
| [0095](0095-file-types-and-icons.md) | OpenPresenter's file types: icons, and opening them from the system | Accepted |
| [0096](0096-app-icon-on-windows-and-linux.md) | The app's icon on Windows and Linux | Accepted |
| [0097](0097-release-builds-on-github.md) | Releases built on GitHub, signed after approval | Accepted (changes 0085, 0092) |
