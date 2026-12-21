# 0019 — File icons, and opening files from the system

- **Status:** Accepted

## Decision

`.opp`, `.opb`, `.oplib`, `.opd` and `.opm` have their own icons and open in OpenPresenter when double-clicked.

**Icons** are drawn from one template by `packaging/file-icons/make-file-icons.py` on a Mac and committed, so other systems' builds need no drawing tools: a page filled with the logo's blue-to-violet gradient, the logo's screen in white, and the type's name in white.

| System | How files reach the app |
|---|---|
| macOS | `Info.plist` declares the types; the system calls `application:openURLs:` |
| Windows | The installer registers each extension; a new copy starts with the path |
| Linux | The AppImage carries the types; a tool such as AppImageLauncher registers them |

**One operator per user.** A copy started while another runs hands over its files through the operator's own local socket and quits. That socket carries only file paths between copies of the operator, never protocol messages, so it isn't a side channel to the output engine.

**Opened files are handled as if dropped on the window** (0006). One that starts OpenPresenter opens instead of the last playlist.

## Why not

- **Two operators at once:** they would fight over one output engine.
- **A button that registers the types on Linux:** the owner chose to rely on AppImage tools.

## Watch out

- **Never replace winit's application delegate on macOS.** winit panics, whatever its documentation says. `macos.rs` adds one method to the delegate's class instead.
- Windows and Linux are built but not yet tried.
