# 0004 — Display assignment, config file and hotplug

- **Status:** Accepted; parts changed by [ADR-0007](0007-safe-display-adding.md) (how displays are added and removed); the config file is replaced by [ADR-0008](0008-local-database-and-library.md) (the local database)
- **Date:** 2026-11-22
- **Phase:** 2

## Context

Phase 2 shows the output on any number of displays. The operator chooses which displays, the choice is remembered between launches, and a display that is unplugged and plugged back in gets its output back without a restart. There is no operator UI yet (Phase 3), so this is done with a config file and the command line.

The project owner decided:

- **Nothing is shown unless the user said so.** With no configuration, the output engine shows nothing on any display and keeps running, waiting for an assignment.
- The config is a small TOML file the user can edit by hand. `serde` and `toml` are approved as dependencies.
- Hotplug is detected by checking once per second.

## Decision

### Config file

`displays.toml` in the OS's standard settings folder:

| OS | Path |
|---|---|
| macOS | `~/Library/Application Support/OpenPresenter/displays.toml` |
| Windows | `%APPDATA%\OpenPresenter\displays.toml` |
| Linux | `$XDG_CONFIG_HOME/openpresenter/displays.toml` (default `~/.config/…`) |

The folder is found with a few lines of our own code, with no extra crate.

```toml
version = 1

[[screen]]
name = "Audience"
displays = ["EPSON PJ", "LG TV"]
```

- A **screen** is a named group of displays. In Phase 2 every screen shows the same content; different content per screen comes later.
- `version` lets the format change later. A file with a newer version is refused rather than misread.
- A display belongs to at most one screen. Assigning it to another screen moves it.
- The file is written atomically (temporary file, then rename), so a crash can't leave half a file.

### Display identity

Displays are matched by **label**:

- The label is the display's name. On **macOS** that's the real name shown in System Settings (for example "Built-in Retina Display"), read from `NSScreen.localizedName`. winit's own macOS name is only a model number.
- If several connected displays have the same name, the first keeps the plain name and the others become `Name #2`, `Name #3`, in the order the OS lists them.
- On Windows and Linux the label is winit's name (for example `\\.\DISPLAY1` on Windows, `HDMI-1` on X11). These are tied to the connector, not the device. Friendlier names there are left for later.

### Command line

- `--list-displays`: connected displays, with their labels and the screen each belongs to.
- `--assign <screen> <display>`: saves the display (number or label) into the screen, creating the screen if needed.
- `--unassign <display>`: removes the display from every screen.
- `--display <display>`, repeatable: uses these displays for this run only. The config file is ignored and nothing is saved.

### Running

- One window and one wgpu surface per assigned, connected display, all sharing one GPU device. The device is created when the first window opens, since there may be none at startup.
- Slides are drawn once per distinct output size and shared by every window of that size.
- **Fades start together.** A new slide fades in only once its image is ready for every open window, and all windows use the same start time. Each window draws at its own refresh rate.
- **Every second** the engine compares the connected displays and the config file (by modification time) with the open windows. It opens windows for newly connected or newly assigned displays, closes the others, and recreates a window if its display moved or changed size. On Wayland, recreating the window is the new fullscreen-on-output request. A new window shows the current slide straight away, without a fade.
- The engine keeps running with no windows. It then has no keyboard, so Ctrl+C in the terminal quits.

## Alternatives considered

| Option | Why not |
|---|---|
| Default to "all displays but the main one" | The owner wants nothing shown unless the user assigned it. |
| OS display-change notifications | No polling, but needs separate unsafe code for macOS, Windows, X11 and Wayland. A once-a-second check costs microseconds. |
| Identify displays by position or index | Changes when cables move or displays are rearranged. |
| JSON or a home-made format | TOML is the easiest to edit by hand, and `serde` is needed for the protocol in Phase 3 anyway. |
| Live file watching (`notify` crate) | A further dependency. The once-a-second check already covers it. |

## Consequences

- The engine wakes once a second even when idle. That's negligible, but no longer strictly zero.
- On Windows and Linux, moving a display to another connector changes its label, so it must be assigned again.
- Two identical displays are told apart only by their order. If the OS reorders them, their assignments swap. That matters only if they belong to different screens.
- Phase 3 can keep this file and edit it through the protocol.
- **Fades run at the slowest display's refresh rate.** Every window is drawn from the one window thread with vsync, so each frame waits for each display in turn. With a 120 Hz, a 75 Hz and a 60 Hz display, all three fade at 60 fps. Fades stay in sync and meet the 60 fps budget, but a display faster than the slowest gets slightly uneven frame timing during fades. Measured on an M1 Pro: a 75 Hz projector's worst frame was ~21 ms instead of ~13 ms. The owner accepted this for Phase 2. Drawing each window on its own thread is listed under Future in `features.md`.
