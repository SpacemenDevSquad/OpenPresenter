# Web renderer

OpenPresenter's slide renderer built as WebAssembly, so the web remote draws the live slide exactly as the displays do (ADR-0023). Later a wireless display will use it too. It reads only what OpenPresenter sends: a playlist, its pictures, videos' posters and fonts.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate, and what JavaScript can call. |
| [`src/playlist.rs`](src/playlist.rs) | Holds a playlist and its pictures and fonts, and draws its slides. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |

## Building

The web remote's release builds it from this repository's `main` branch:

```sh
cargo build -p web-renderer --target wasm32-unknown-unknown --profile web
wasm-bindgen --target web --remove-name-section --out-dir pkg target/wasm32-unknown-unknown/web/web_renderer.wasm
```

`wasm-bindgen` must be the version in `Cargo.lock`. The web remote draws slides only when its renderer's data fingerprint matches OpenPresenter's (`model::DATA_FINGERPRINT`), so every OpenPresenter release has a web remote release beside it.
