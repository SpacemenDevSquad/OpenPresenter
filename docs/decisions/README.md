# Architecture decisions

Short notes on why OpenPresenter is the way it is: what we chose, what we passed on, and what to watch out for.

| # | Decision |
|---|---|
| [0001](0001-architecture.md) | Two programs, one protocol |
| [0002](0002-rendering-and-fonts.md) | Slides are drawn once; fonts come from one folder |
| [0003](0003-displays.md) | Displays: naming, hotplug and never locking the user out |
| [0004](0004-storage-and-files.md) | One local database, and OpenPresenter's files |
| [0005](0005-slides-and-elements.md) | Slides, decks and elements |
| [0006](0006-editing.md) | Editing slides and playlists |
| [0007](0007-song-imports.md) | Importing songs: ProPresenter 7 and lyrics text |
| [0008](0008-powerpoint-import.md) | PowerPoint import: a picture of each slide |
| [0009](0009-pictures-and-gifs.md) | Pictures and animated GIFs |
| [0010](0010-overlays.md) | Overlays: props, themes and screens |
| [0011](0011-videos.md) | Videos |
| [0012](0012-sound.md) | Sound |
| [0013](0013-live-input.md) | Live Input: cameras, sound inputs and display capture |
| [0014](0014-macros.md) | Macros |
| [0015](0015-menus-and-keys.md) | The menu bar, command keys and hotkeys |
| [0016](0016-settings-credits-and-logs.md) | Settings, Credits and logs |
| [0017](0017-packaging-and-releases.md) | Packaging and releases |
| [0018](0018-updates.md) | Updates, signed by the developer |
| [0019](0019-file-types-and-opening.md) | File icons, and opening files from the system |
| [0020](0020-operator-look.md) | The operator window's look |
| [0021](0021-code-layout.md) | How the code is laid out, and a README for each part |
| [0022](0022-scripture.md) | Scripture: downloading Bible translations |
| [0023](0023-network-remote.md) | The network server and remotes |
| [0024](0024-mirroring.md) | Mirroring: a second OpenPresenter editing the first's playlist |

## Writing one

**Keep each note true today.** When a decision changes, edit its note in the same change; git keeps the old wording. Copy [`0000-template.md`](0000-template.md) to the next number only for a topic no note covers, and add it above.

Write down a major dependency, a file format or protocol design, an architecture change, or a workaround for one system. Leave out what the code already says, version bumps, and step-by-step UI detail.

## The old numbers

Until December 2026 there were 97 notes, one per step. They were merged into these. Commit messages and old pull requests use the old numbers:

| Now | Was |
|---|---|
| 0001 | 0001, 0005, 0012 |
| 0002 | 0002, 0021, fonts in 0009 |
| 0003 | 0003, 0004, 0007 |
| 0004 | 0006, 0008, 0020, 0049–0052, 0091 |
| 0005 | 0009, 0010, 0013, 0015, 0017, 0019, 0028, 0060, 0061, 0063 |
| 0006 | 0011, 0018, 0057–0059, 0062, 0077, the editor in 0009 and 0010, dropped files in 0016 |
| 0007 | 0016, 0022, the import in 0017 |
| 0008 | 0030–0033 |
| 0009 | 0023, 0054 |
| 0010 | 0024–0027, 0029, 0034–0036, 0072 |
| 0011 | 0037–0045, 0048, 0053 |
| 0012 | 0046, 0055, 0056, 0080, sound devices in 0047 |
| 0013 | 0073, 0076, 0078, 0079 |
| 0014 | 0064–0071, 0081, 0082, undo in 0072 |
| 0015 | 0014, 0074, 0075 |
| 0016 | 0047, 0083, 0090 |
| 0017 | 0084–0089, 0093, 0096, 0097 |
| 0018 | 0092, 0094 |
| 0019 | 0095 |

To read an original: `git show 688f801:docs/decisions/` lists them, and `git show 688f801:docs/decisions/<file>` prints one.
