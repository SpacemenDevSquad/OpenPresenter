# 0051 — Recent files, and reopening the last file

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9

## Context

The owner asked:
- When OpenPresenter starts, it should open **the file that was open when it last quit**; if that file can't be found, it starts as usual.
- **File → Open Recent** should list the **most recently opened files by name**, up to 10.
- A recent file that can't be found (moved, deleted, on a disconnected drive) **says so and stays listed** (the owner's choice).

## Decision

- The operator keeps, in `settings`:
  - `recent.files`: the last 10 playlists opened or saved under a new name, newest first, one path per line;
  - `recent.last`: the file open at quit, empty when the playlist had no file.
- **Starting:** once connected to the output engine, a file given on the command line opens first. Next comes what the output engine still shows, if only the operator restarted. Otherwise the last file opens if it is there. If it isn't, OpenPresenter starts empty, without a message.
- **File → Open Recent** lists the names, or "No Recent Files". Choosing one asks about unsaved changes as File → Open does. One that can't be found shows a message and stays listed, in case its drive comes back.

## Alternatives considered

- **Removing missing files from the list** — the owner chose to keep them.
- **Showing full paths in the menu** — long; the owner asked for names.

## Consequences

- Two files with the same name in different folders look alike in the menu; the message for a missing one shows its full path.
