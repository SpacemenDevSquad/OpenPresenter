# Protocol

The messages the operator and the output engine send each other, and the only way they talk. Commands go to the output engine, and events come back. The two programs check on connecting that they are the same app version, so messages can change freely between versions.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: the rules of the protocol, and what other crates can use. |
| [`src/messages.rs`](src/messages.rs) | The messages each side can send, and turning them into lines of JSON and back. |
| [`src/commands.rs`](src/commands.rs) | Everything the operator can ask for, such as going to a slide or clearing the screen. |
| [`src/events.rs`](src/events.rs) | What the output engine reports, such as which slide is live. |
| [`src/displays.rs`](src/displays.rs) | What is known about a display: its name, size and place, and how it is split into outputs. |
| [`src/previews.rs`](src/previews.rs) | How pop-out preview windows look: the operator's theme colors. |
| [`src/props.rs`](src/props.rs) | Which props are showing, and where. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
