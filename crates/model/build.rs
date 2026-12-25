//! Works out `DATA_FINGERPRINT`: a hash of this crate's code, which changes
//! whenever the data layout might. `postcard` stores no field names, so a
//! program can only read data written with the same types; the web remote
//! compares fingerprints before drawing slides (ADR-0023).

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=src");
    let source = Path::new("src");
    let mut files = Vec::new();
    collect(source, &mut files);
    // The same order and text on every system.
    let mut named: Vec<(String, PathBuf)> = files
        .into_iter()
        .filter_map(|file| {
            let relative = file.strip_prefix(source).ok()?;
            let name = relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            Some((name, file))
        })
        .collect();
    named.sort();
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    let mut add = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u128::from(*byte)).wrapping_mul(0x0000000001000000000000000000013b);
        }
    };
    for (name, file) in &named {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        add(name.as_bytes());
        add(b"\0");
        // Comments and blank lines can't change the layout.
        for line in text.lines().map(str::trim) {
            if !line.is_empty() && !line.starts_with("//") {
                add(line.as_bytes());
                add(b"\n");
            }
        }
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    let code = format!("\"{hash:032x}\"");
    if let Err(error) = std::fs::write(out.join("fingerprint.rs"), code) {
        println!("cargo:warning=couldn't write the data fingerprint: {error}");
    }
}

/// Every `.rs` file under `folder`.
fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            files.push(path);
        }
    }
}
