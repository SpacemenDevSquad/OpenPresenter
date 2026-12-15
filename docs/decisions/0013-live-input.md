# 0013 — Live Input: cameras, sound inputs and display capture

- **Status:** Accepted

## Decision

A **Live Input** element is **Video** (a camera or capture card), **Audio** (a sound input, shown as an icon only the operator sees) or **Display Capture**. It can go on slides, props and screens, and Video and Display Capture are sized, layered and cropped like a video. Video is picture only: its sound is a second Live Input.

- The output engine shows the live picture. The operator shows a placeholder, with a small preview (or a wave for sound) in the sidebar while the element is selected; for that, `media` opens the source itself.
- A source that isn't plugged in shows **nothing** to the audience.
- **Cameras and displays stay open** while the playlist or a screen uses them, because a camera takes about a second to start. Off screen, their pictures stop at a valve right after the source, so they cost almost nothing.
- Sound inputs open only when their slide goes live, or they would be heard.
- Players run on threads of their own: finding a device takes up to 150 ms.
- Displays OpenPresenter outputs to are offered for capture too, marked "(Output)".

## Why not

- **The output engine sending preview pictures to the operator:** a steady stream of pictures between the programs.
- **A message when a camera is missing:** the owner chose to show the audience nothing.

## Watch out

- A camera's light stays on while the playlist uses it.
- macOS asks for camera, microphone and Screen Recording permission; `Info.plist` holds the reasons.
- Wayland has no display capture. Some Windows capture cards allow only one program, so the preview may say "Not available".
