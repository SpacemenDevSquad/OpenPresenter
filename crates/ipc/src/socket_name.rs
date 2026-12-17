//! Where the two programs find each other.

use interprocess::local_socket::Name;
use std::path::PathBuf;

/// Where the socket lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocketName {
    /// A socket file (macOS, Linux).
    Path(PathBuf),
    /// A named pipe name (Windows).
    Pipe(String),
}

impl SocketName {
    /// The socket for the current user.
    pub fn for_current_user() -> Self {
        Self::with_suffix("")
    }

    /// The operator's own socket for the current user: one running operator
    /// receives files opened by a second copy (ADR-0019).
    pub fn for_operator() -> Self {
        Self::with_suffix("-operator")
    }

    /// A separate socket for tests, so they never touch a running app.
    pub fn for_test(test_name: &str) -> Self {
        Self::with_suffix(&format!("-test-{test_name}-{}", std::process::id()))
    }

    #[cfg(windows)]
    fn with_suffix(suffix: &str) -> Self {
        Self::Pipe(format!("openpresenter-{}{suffix}", user_name()))
    }

    #[cfg(not(windows))]
    fn with_suffix(suffix: &str) -> Self {
        Self::Path(user_socket_folder().join(format!("openpresenter{suffix}.sock")))
    }

    pub(crate) fn to_name(&self) -> std::io::Result<Name<'_>> {
        match self {
            Self::Path(path) => {
                use interprocess::local_socket::{GenericFilePath, ToFsName};
                path.as_path().to_fs_name::<GenericFilePath>()
            }
            Self::Pipe(name) => {
                use interprocess::local_socket::{GenericNamespaced, ToNsName};
                name.as_str().to_ns_name::<GenericNamespaced>()
            }
        }
    }
}

/// A folder only the current user can open: `TMPDIR` on macOS (per-user),
/// `XDG_RUNTIME_DIR` on Linux, or the shared temporary folder as a last
/// resort (the socket name then includes the user name).
#[cfg(not(windows))]
fn user_socket_folder() -> PathBuf {
    let from_env = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let preferred = if cfg!(target_os = "macos") {
        from_env("TMPDIR")
    } else {
        from_env("XDG_RUNTIME_DIR")
    };
    preferred.unwrap_or_else(|| std::env::temp_dir().join(format!("openpresenter-{}", user_name())))
}

/// The user's login name, made safe for a file or pipe name.
fn user_name() -> String {
    let name = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "user".to_string());
    name.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect()
}
