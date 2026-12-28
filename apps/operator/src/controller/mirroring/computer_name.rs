//! The computer's name, which a person's name starts as (ADR-0024). Read
//! only when Mirroring needs it, never at startup.

/// The computer's name, or "OpenPresenter" if it can't be read. Asked
/// of the system once per run.
pub(crate) fn computer_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(read_name).clone()
}

fn read_name() -> String {
    let name = system_name().unwrap_or_default();
    let cleaned = network::clean_name(&tidy(&name));
    if cleaned == network::clean_name("") {
        "OpenPresenter".to_owned()
    } else {
        cleaned
    }
}

/// A host name as people would write it: "Peters-MacBook.local" becomes
/// "Peters MacBook".
fn tidy(name: &str) -> String {
    let name = name.trim();
    let name = name.strip_suffix(".local").unwrap_or(name);
    name.replace('-', " ")
}

#[cfg(target_os = "windows")]
fn system_name() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

#[cfg(not(target_os = "windows"))]
fn system_name() -> Option<String> {
    let output = std::process::Command::new("hostname").output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/computer_name.rs"]
mod tests;
