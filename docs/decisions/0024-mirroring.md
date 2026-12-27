# 0024 — Mirroring: a second OpenPresenter editing the first's playlist

- **Status:** Accepted, being built

## Decision

**One OpenPresenter (the master) lets others (mirrors) edit its open playlist and run its service.** A mirror connects with Connection → Mirror OpenPresenter Instance…, typing the master's address and port. The master needs Networking on (0023) and Settings → Connections → Mirroring on; mirrors use the same port as remotes. **No circles:** a mirror's own networking is off while it mirrors (its remotes are let go, and it comes back after), and an OpenPresenter with mirrors connected or pairing can't mirror another. Otherwise two OpenPresenters could mirror each other.

**What a mirror can do:** edit the master's open playlist, take slides live on the master's displays, and use the master's quick menu: run pinned macros, put props on and off, start, stop and reset timers (not make them). Save saves the master's file on the master; Save As and Open are off. A mirror can't see the master's library, macros, props, themes or screens: the Show sidebar has only Playlist and Reflow, and Overlays and Macros are hidden. The mirror's own playlist and library are set aside, untouched, and come back when it disconnects. Its own displays go blank while it mirrors.

**Edits are live, slide by slide.** What changed is sent as it changes, a few times a second during a drag or while typing: the slides, decks and dividers that differ, and where they moved. The master orders every change and passes it on to the other mirrors. Two people never edit the same element: **selecting an element locks it** to whoever selected it, until they deselect it, leave the slide or disconnect. Nobody else can select, move, change or delete it meanwhile. Moving, duplicating or deleting a whole slide stays allowed; deleting it drops its locks.

**Everyone shows who is where.** Each person (the master's too) has a name and a highlight color, set in Mirroring. The others' faces sit in the top bar beside the displays, and the master gets a toast when a mirror connects or leaves. A mirror's top bar shows the master's address instead of the playlist's name; its title and saved dot follow the master's. A slide open in someone's Edit tab has a border in the color of whoever there changed the playlist last, and their faces, overlapping when several are on it. A locked element is outlined in its holder's color, on the slide and in the element list. Typing in a Reflow box holds that box the same way, and shows the typer on its slide; a held box can't be typed in, split or joined in Reflow. Each person tells the master the slide they have open and what they hold; if two take one element at once, whoever the master heard from first keeps it and the other lets go.

**Undo undoes only your own changes:** someone else's change is applied to every undo and redo step too, so going back takes out only yours.

**Tags, not positions.** Playlist items, slides and elements each carry a `model::Tag` while open. Positions shift when someone adds or deletes a slide; tags follow the thing. Tags are never saved (`serde` skips them, and loading makes new ones), and take no part in `==` or hashing, so files, undo and thumbnails are unchanged. A copy keeps its original's tag, so `model::retag_copies` gives copies new ones before a change is sent. Tags are half random per run, so two computers don't make the same one.

**What is kept.** Paired mirrors, the Mirroring switches and this person's name and color go in the settings table (`mirroring.*`), and a mirror remembers its last master there too: a new table would set every library aside (pre-release libraries are checked table by table). The playlist's pictures, sounds and fonts are sent once each, as `.opp` files carry them. Videos are large and only the master plays them: everyone gets a video's record and poster, for the editor, and when a mirror adds a video the master pulls its file 8 MB at a time, asking for each part once the last is written, so a long video never sits in memory. A video whose file isn't here is recorded as kept as added, so nothing tries to convert it; once its file arrives, the master converts it if the mirror hadn't.

**The quick menu** on a mirror is the master's: the master sends its pinned macros, props (with their pictures) and timers whenever they change, and a press goes back as what it wants (run, on or off, start or stop, reset), done as a Controller's press would be (0023). A mirror can't make, change or delete them; its own timers wait until mirroring ends.

**Live control** can be taken from mirrors: with "Allow mirrored users to control live slides" off (it starts on), the master ignores every live change from them, slides, clear, black and the quick menu alike, and a mirror that tries says so in a toast. Editing stays allowed.

**Live Inputs** on a mirror play on the master, so their Source menus list the master's cameras, sound inputs and displays, asked for each time one is selected. The preview is the master's too: the master opens the source and sends a small JPEG (320 pixels wide) five times a second, and the sound's level ten times a second, only while the mirror has that Live Input selected in Edit. It is for checking what comes in, not for an audience, so it is kept light on the network.

**What a mirror does live** goes through the same `Command`s as the master's buttons: the mirror's link hands them to the master instead of its own output engine, and the master does only slide changes, clear, black, taking props off and pausing or seeking media. The whole playlist is never sent that way, only as changes.

## Why not

- **Merging keystrokes, as shared documents do:** far more work, and probably a dependency. Locking elements means two people never type in the same box.
- **Tags saved in files:** a file-format change; every playlist and library from earlier builds would stop opening.
- **Sending the whole playlist on every change:** fine for a playlist of text, too slow with pictures on every slide.
- **Streaming the preview as video:** smoother, but far more work and bandwidth for a picture only checked at a glance.
- **Finding masters automatically (mDNS):** a later step; typing the address needs no dependency.

## Watch out

- Locks are kept by the Edit tab and the Reflow tab. The Show tab's slide actions (themes, labels) don't check them yet.

- Anything that copies a slide or element must leave it to `retag_copies`, or two things share a name and changes go to the wrong one.
