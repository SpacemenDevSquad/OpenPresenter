# HTTPS

OpenPresenter's one HTTPS client, used to fetch updates, Bible translations and the Web Remote. It trusts what the computer trusts and says only that it is OpenPresenter.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | Makes the client, and reads a response up to a size limit. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
