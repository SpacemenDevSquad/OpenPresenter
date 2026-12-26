//! Windows: the system's open and save dialogs (COM), and messages in a
//! window of our own.

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

pub(crate) mod files;
pub(crate) mod look;
pub(crate) mod message;

use std::path::PathBuf;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{IShellItem, SIGDN_FILESYSPATH};

/// COM, started on this thread for as long as it lives. The window's
/// thread usually has it already (winit starts it for drag and drop); then
/// this only counts one more user, as COM wants.
struct Com {
    started: bool,
}

impl Com {
    fn start() -> Com {
        // SAFETY: starting COM on the calling thread has no other
        // requirement. A thread already in another mode answers
        // RPC_E_CHANGED_MODE, and is then left alone.
        let result =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Com {
            started: result.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.started {
            // SAFETY: balances the successful `CoInitializeEx` above, on
            // the same thread (`Com` is neither Send nor shared).
            unsafe { CoUninitialize() };
        }
    }
}

/// The file system path of a shell item.
fn path_of(item: &IShellItem) -> Option<PathBuf> {
    // SAFETY: `GetDisplayName` returns a string that COM allocated; it is
    // copied, then freed once, with `CoTaskMemFree`.
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0 as *const _));
        path.ok().map(PathBuf::from)
    }
}
