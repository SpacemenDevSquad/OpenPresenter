# Output engine

The program that puts slides, videos and sounds on the displays, and keeps them there even if the operator app closes.

## Files in `src/`

| File | What it does |
|---|---|
| [`src/main.rs`](src/main.rs) | Starts the program: reads the options, starts the logs and opens the window thread. |
| [`src/cli.rs`](src/cli.rs) | Reads the few command-line options, which are for troubleshooting. |
| [`src/server.rs`](src/server.rs) | Listens for the operator and passes messages both ways, on threads of its own so the displays never wait. |
| [`src/server/log_throttle.rs`](src/server/log_throttle.rs) | One log line a minute for clients that keep reconnecting. |
| [`src/gstreamer_setup.rs`](src/gstreamer_setup.rs) | Starts GStreamer, using the plugins that come with an installed copy, and lists devices one list at a time, starting the device providers itself. |

## `src/app/`

The heart of the program: the thread that owns the windows on the displays and knows what is live. It takes in commands, decides what each display shows and when it is drawn again.

| File | What it does |
|---|---|
| [`src/app/mod.rs`](src/app/mod.rs) | The window thread itself: what it does when it starts, when a message arrives and when the system sends an event. |
| [`src/app/running.rs`](src/app/running.rs) | Everything the program keeps while it runs. |
| [`src/app/shown_text.rs`](src/app/shown_text.rs) | Fills in what macros change by class, timers and the time on the live slides, props and screens, redrawing only what changed; ticks each second while the time shows. |
| [`src/app/client_commands.rs`](src/app/client_commands.rs) | Does what the operator, or a key on a display, asks. |
| [`src/app/display_setup.rs`](src/app/display_setup.rs) | Keeps track of which displays are used, and adds, tries and removes them. |
| [`src/app/output_windows.rs`](src/app/output_windows.rs) | Opens, closes and resizes the window on each display. |
| [`src/app/split.rs`](src/app/split.rs) | Displays split into several outputs: which outputs each window has, and where. |
| [`src/app/previews.rs`](src/app/previews.rs) | Opens, draws and closes pop-out preview windows of a display, in the operator's theme. |
| [`src/app/presentation.rs`](src/app/presentation.rs) | Keeps the presentation, and the screens and transitions it is shown with. |
| [`src/app/redraw.rs`](src/app/redraw.rs) | Decides when each display is drawn again, so nothing is drawn while nothing changes. |
| [`src/app/transition.rs`](src/app/transition.rs) | Works out how far a transition from one image to the next has come, and the shader's numbers for its kind. |
| [`src/app/pointer.rs`](src/app/pointer.rs) | Shows the close button when the pointer moves over a display, and hides the pointer again. |
| [`src/app/content/update.rs`](src/app/content/update.rs) | Brings every display up to date with what is live. |
| [`src/app/content/image.rs`](src/app/content/image.rs) | Puts together what one display shows: slide, videos, live pictures and props. |
| [`src/app/content/prepare.rs`](src/app/content/prepare.rs) | Has the slides that are likely to come next drawn ahead. |
| [`src/app/content/finished.rs`](src/app/content/finished.rs) | Takes in the images that were drawn ahead. |
| [`src/app/playing/video.rs`](src/app/playing/video.rs) | Plays the videos and GIFs on the live slide. |
| [`src/app/playing/sound.rs`](src/app/playing/sound.rs) | Plays the sounds on the live slide. |
| [`src/app/playing/transport.rs`](src/app/playing/transport.rs) | Pauses and moves the live slide's only video or sound, and tells the operator where it is. |
| [`src/app/playing/live_input.rs`](src/app/playing/live_input.rs) | Runs the cameras, displays and sound inputs on the live slide. |
| [`src/app/playing/volume.rs`](src/app/playing/volume.rs) | Works out how loud everything is. |
| [`src/app/playing/video_error.rs`](src/app/playing/video_error.rs) | Says on the display that a video can't play. |
| [`src/app/playing/wake.rs`](src/app/playing/wake.rs) | Lets players wake the window thread for a new picture or a lost sound device. |

## `src/audio/`

Where sound goes.

| File | What it does |
|---|---|
| [`src/audio/output.rs`](src/audio/output.rs) | Finds the sound device chosen in the settings, away from the window thread, and plays through it. |

## `src/displays/`

The displays connected to the computer: finding them, telling them apart and covering them.

| File | What it does |
|---|---|
| [`src/displays/connected.rs`](src/displays/connected.rs) | Lists the connected displays and gives each a name of its own. |
| [`src/displays/list.rs`](src/displays/list.rs) | Prints the displays and exits, for `--list-displays`. |
| [`src/displays/ring.rs`](src/displays/ring.rs) | Draws the red ring around the display that is being chosen. |
| [`src/displays/macos.rs`](src/displays/macos.rs) | Covers a whole display on macOS, menu bar included; puts a pop-out preview's window buttons in its own top row. |

## `src/gpu/`

Everything that talks to the graphics card. Slides arrive as finished images, so a frame only places and blends them.

| File | What it does |
|---|---|
| [`src/gpu/device.rs`](src/gpu/device.rs) | Opens the graphics card, and connects it to each window. |
| [`src/gpu/surface.rs`](src/gpu/surface.rs) | Draws one output, into its part of a window. |
| [`src/gpu/window_surface.rs`](src/gpu/window_surface.rs) | A window's drawing surface, for displays and previews alike. |
| [`src/gpu/preview.rs`](src/gpu/preview.rs) | Draws a pop-out preview: the display's picture, rounded, on the operator's backdrop. |
| [`src/gpu/preview.wgsl`](src/gpu/preview.wgsl) | The shader that does it. |
| [`src/gpu/preview_header.rs`](src/gpu/preview_header.rs) | The row at the top of a pop-out preview: the display's name and frame times. |
| [`src/gpu/preview_label.wgsl`](src/gpu/preview_label.wgsl) | The shader that draws that row's text in the theme's colors. |
| [`src/gpu/presenter.rs`](src/gpu/presenter.rs) | Waits for each display's next frame on a thread of its own, so each keeps its refresh rate. |
| [`src/gpu/textures.rs`](src/gpu/textures.rs) | Keeps images on the graphics card. |
| [`src/gpu/yuv.rs`](src/gpu/yuv.rs) | Turns videos' YUV frames into RGB on the graphics card. |
| [`src/gpu/yuv.wgsl`](src/gpu/yuv.wgsl) | The shader that does it. |
| [`src/gpu/composer.rs`](src/gpu/composer.rs) | Puts several images together into one. |
| [`src/gpu/pipelines.rs`](src/gpu/pipelines.rs) | Sets up the shader programs and what they are given. |
| [`src/gpu/shader.wgsl`](src/gpu/shader.wgsl) | The shader programs that place and blend images, and draw each transition. |
| [`src/gpu/prop.wgsl`](src/gpu/prop.wgsl) | The shader program that brings a prop on and takes it off with its transition. |
| [`src/gpu/badge.rs`](src/gpu/badge.rs) | Draws the small label in a corner of a display. |
| [`src/gpu/frame_stats.rs`](src/gpu/frame_stats.rs) | Measures how long frames take, for the `--debug` overlay. |

## `src/live_input/`

Cameras, capture cards, displays and sound inputs that are shown or heard on a slide.

| File | What it does |
|---|---|
| [`src/live_input/mod.rs`](src/live_input/mod.rs) | Starts and stops a live input, and hands over its newest picture. |
| [`src/live_input/pipelines.rs`](src/live_input/pipelines.rs) | Builds the GStreamer pipelines for each kind of input. |
| [`src/live_input/camera_modes.rs`](src/live_input/camera_modes.rs) | Picks the size and speed a camera runs at. |
| [`src/live_input/screen_source.rs`](src/live_input/screen_source.rs) | Captures a display, in each system's own way. |

## `src/slides/`

Which slide is live, what is laid over it, and drawing slides ahead of time.

| File | What it does |
|---|---|
| [`src/slides/show.rs`](src/slides/show.rs) | Knows which slide is live and whether the displays are cleared or black. |
| [`src/slides/props.rs`](src/slides/props.rs) | Knows which props are on which displays, and how far each has come on or gone off. |
| [`src/slides/classes.rs`](src/slides/classes.rs) | Keeps the changes that macros make to text boxes and elements by their class name. |
| [`src/slides/live_texts.rs`](src/slides/live_texts.rs) | Fills in text boxes showing a timer or the time of day, in any time zone. |
| [`src/slides/prerender/mod.rs`](src/slides/prerender/mod.rs) | Draws slides on a background thread, so showing one never waits. |
| [`src/slides/prerender/stored_media.rs`](src/slides/prerender/stored_media.rs) | Reads pictures, videos and sounds from the library. |

## `src/video/`

Playing videos and animated GIFs.

| File | What it does |
|---|---|
| [`src/video/decoders.rs`](src/video/decoders.rs) | Uses the video decoders chosen in Settings: Auto, hardware or software. |
| [`src/video/gif.rs`](src/video/gif.rs) | Plays an animated GIF, keeping only the newest picture in memory. |
| [`src/video/player/mod.rs`](src/video/player/mod.rs) | Plays a video with GStreamer, and hands over each picture as it is due. |
| [`src/video/player/trim.rs`](src/video/player/trim.rs) | Works out which part of a video plays, and what it skips. |
| [`src/video/player/control.rs`](src/video/player/control.rs) | Pauses a video, moves it, and plays it again after it ends. |
| [`src/video/player/seeking.rs`](src/video/player/seeking.rs) | Makes jumps from Show's bar one at a time, keeping only the newest waiting one. |
| [`src/video/player/sink.rs`](src/video/player/sink.rs) | Where a video's pictures arrive, including the one a paused video stops on after a jump. |
| [`src/video/player/frame.rs`](src/video/player/frame.rs) | Hands a decoded picture to the graphics card: a video's YUV planes, or a live picture's RGBA. |

Each `mod.rs` that isn't listed only names the files in its folder.

## `tests/`

The tests, kept apart from the code. `tests/unit/` has the same folders as `src/`, with one file of tests for each file that has any.

## Beside the folders

| File | What it does |
|---|---|
| [`build.rs`](build.rs) | Gives the Windows program its icon. |
| [`Cargo.toml`](Cargo.toml) | The app's name and the crates it uses. |
