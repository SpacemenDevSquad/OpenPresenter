# 0024 — Mirroring: a second OpenPresenter editing the first's playlist

- **Status:** Accepted, being built

## Decision

**One OpenPresenter (the master) lets others (mirrors) edit its open playlist and run its service.** A mirror connects with Connection → Mirror OpenPresenter Instance…, typing the master's address and port. The master needs Networking on (0023) and Settings → Connections → Mirroring on; mirrors use the same port as remotes. **No circles:** a mirror's own networking is off while it mirrors (its remotes are let go, and it comes back after), and an OpenPresenter with mirrors connected or pairing can't mirror another. Otherwise two OpenPresenters could mirror each other.

**What a mirror can do:** edit the master's open playlist, take slides live on the master's displays, and use the master's quick menu: run pinned macros, put props on and off, start, stop and reset timers (not make them). Save saves the master's file on the master; Save As and Open are off. A mirror can't see the master's library, macros, props, themes or screens: the Show sidebar has only Playlist and Reflow, and Overlays and Macros are hidden. The mirror's own playlist and library are set aside, untouched, and come back when it disconnects. Its own displays go blank while it mirrors.

**Edits are live, slide by slide.** What changed is sent as it changes, a few times a second during a drag or while typing: the slides, decks and dividers that differ, and where they moved. The master orders every change and passes it on to the other mirrors. Two people never edit the same element: **selecting an element locks it** to whoever selected it, until they deselect it, leave the slide or disconnect. Nobody else can select, move, change or delete it meanwhile. Moving, duplicating or deleting a whole slide stays allowed; deleting it drops its locks.

**Everyone shows who is where.** Each person (the master's too) has a name and a highlight color, set in Mirroring. The others' faces sit in the top bar beside the displays, and the master gets a toast when a mirror connects or leaves. A mirror's top bar shows the master's address instead of the playlist's name; its title and saved dot follow the master's. A slide being edited has a border in the color of whoever changed it last and round icons with their initials, overlapping when several are on it. A locked element is outlined in its holder's color.

**Undo undoes only your own changes:** someone else's change is applied to every undo and redo step too, so going back takes out only yours.

**Tags, not positions.** Playlist items, slides and elements each carry a `model::Tag` while open. Positions shift when someone adds or deletes a slide; tags follow the thing. Tags are never saved (`serde` skips them, and loading makes new ones), and take no part in `==` or hashing, so files, undo and thumbnails are unchanged. A copy keeps its original's tag, so `model::retag_copies` gives copies new ones before a change is sent. Tags are half random per run, so two computers don't make the same one.

**What is kept.** Paired mirrors, the Mirroring switches and this person's name and color go in the settings table (`mirroring.*`), and a mirror remembers its last master there too: a new table would set every library aside (pre-release libraries are checked table by table). The playlist's pictures, sounds and fonts are sent once each, as `.opp` files carry them; videos aren't sent yet.

**What a mirror does live** goes through the same `Command`s as the master's buttons: the mirror's link hands them to the master instead of its own output engine, and the master does only slide changes, clear, black, taking props off and pausing or seeking media. The whole playlist is never sent that way, only as changes.

## Why not

- **Merging keystrokes, as shared documents do:** far more work, and probably a dependency. Locking elements means two people never type in the same box.
- **Tags saved in files:** a file-format change; every playlist and library from earlier builds would stop opening.
- **Sending the whole playlist on every change:** fine for a playlist of text, too slow with pictures on every slide.
- **Finding masters automatically (mDNS):** a later step; typing the address needs no dependency.

## Watch out

- Anything that copies a slide or element must leave it to `retag_copies`, or two things share a name and changes go to the wrong one.
