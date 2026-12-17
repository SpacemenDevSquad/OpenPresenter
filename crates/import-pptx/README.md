# PowerPoint import

Turns a PowerPoint file into one picture per slide, so every slide looks exactly as it was drawn. PowerPoint or LibreOffice, whichever the user has installed, saves the file as a PDF, and this crate draws its pages. Only the operator uses it.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The start of the crate: imports a file, and draws each PDF page as a picture. |
| [`src/convert/mod.rs`](src/convert/mod.rs) | Picks the installed app, runs it, and stops it if the user cancels. |
| [`src/convert/powerpoint_macos.rs`](src/convert/powerpoint_macos.rs) | Saves the PDF with PowerPoint on macOS. |
| [`src/convert/powerpoint_windows.rs`](src/convert/powerpoint_windows.rs) | Saves the PDF with PowerPoint on Windows. |
| [`src/convert/powerpoint_other.rs`](src/convert/powerpoint_other.rs) | Stands in on systems that have no PowerPoint. |
| [`src/convert/libre_office.rs`](src/convert/libre_office.rs) | Finds LibreOffice, and saves the PDF with it. |
| [`src/convert/temp_folder.rs`](src/convert/temp_folder.rs) | Gives each conversion a temporary folder, and deletes any that were left behind. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. |
