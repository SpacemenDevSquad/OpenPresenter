# 0003 — Displays: naming, hotplug and never locking the user out

- **Status:** Accepted

## Decision

**Nothing shows on a display unless the user added it.** The output engine runs with no windows until then.

**Names.** A display is known by its label: its real name on macOS (`NSScreen.localizedName`), winit's name elsewhere (`\\.\DISPLAY1`, `HDMI-1`), with `#2`, `#3` added to duplicates. A name the user gives it in Settings is the operator's alone; macros and screens use the label.

**Hotplug.** Once a second the engine compares connected displays and the saved setup with its windows, and opens, closes or recreates windows to match. A reconnected display shows the live slide straight away.

**Adding is safe** (`AddDisplay`, `ConfirmDisplay`, `RemoveDisplay`, `HighlightDisplay`). The owner once covered their only usable screen and had to restart the computer. So:

- A new display is **on trial for 15 seconds** and removed unless confirmed. The timer is in the output engine, because the operator may be the thing that is covered. Only confirmed displays are saved.
- The display being pointed at gets a **red ring**: four thin click-through windows along its edges, above its output window. An output of a split display (as when Create New Ratio takes an output's shape) gets one around its part.
- Moving the mouse over an output shows a **✕** for 3 seconds, which removes that display.

**Split displays** (`SetDisplaySplits`). A laptop with too few display ports can feed a video splitter, which the computer sees as one display. Settings → Displays → Edit splits a display into a grid of equal outputs, up to 4 × 4. Each output is labeled `<display> (<column>,<row>)` and stands for a display everywhere: its own name, screen, live preview, props and macro blocks. An unsplit display keeps its own label. An output turned off is black and costs nothing. The output engine keeps one window per display and draws all its outputs into it in one pass, each in its own viewport. How a display is split is the operator's setting (`display.split.<label>`), not a database table, and is sent after connecting and on every change; removing an output clears its name and screen.

**Pop-out previews** (`PopOutPreview`, `SetPreviewLook`). The button at the top-left of the Show sidebar's preview opens a normal window on the computer's own screen that shows what that display shows, rounded, on the operator's backdrop. A row at its top has the display's name and its size and frame times, always, even without `--debug`; on macOS the window's buttons share that row. The operator sends its theme's colors after connecting and when the theme changes, and open previews follow. The output engine owns the window, with wgpu only, no Slint: the display draws the same frame into the preview's texture in the same pass, so the preview is exactly what the screen shows and costs nothing while nothing moves. It closes with its close button or when the display goes. Asking again brings it forward.

**macOS windows.** Output windows are borderless and sit just above the menu bar's level, on their display in every Space. They do not use system fullscreen, where the menu bar and title bar sometimes appeared on the projector. Windows and Linux use winit's borderless fullscreen; on Wayland that is a fullscreen-on-output request.

## Why not

- **The system's display-change notifications:** separate unsafe code per system, to save a check that costs microseconds.
- **Identifying displays by position:** changes when a cable moves.
- **A trial timer in the operator:** fails in exactly the case it is for.
- **The screen-saver window level:** would cover system alerts too.
- **A window per output on a split display:** the system would place them, not the splitter's grid, and each would wait for its own frame.

## Watch out

- On Windows and Linux, moving a display to another connector changes its label. Two identical displays are told apart only by the system's order.
- Wayland has no red ring: apps can't place windows there.
- A new window may not take its first frame before it is on screen, so a preview tries a skipped frame again a few times, 250 ms apart.
- `apps/output/src/displays/macos.rs` has one `unsafe` block to re-check whenever winit is upgraded.
