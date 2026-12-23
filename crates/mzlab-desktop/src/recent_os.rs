//! The system's own recent list of the app: the menu of its Dock icon on macOS, the jump list of its taskbar button on Windows. The system keeps it and shows only
//! files that are still there; a choice comes back like a double click (`open.rs`). Nothing on Linux, and nothing in portable mode, which leaves no trace on the computer.

use std::path::{Path, PathBuf};

/// The system shows about ten: of one big opening only the first ones go there.
const MOST: usize = 10;

/// What goes to the system, the first file last because the system puts the newest on top.
fn chosen(paths: &[PathBuf]) -> Vec<&Path> {
    paths
        .iter()
        .take(MOST)
        .rev()
        .map(PathBuf::as_path)
        .collect()
}

/// Adds the files. macOS: on the main thread.
#[cfg(target_os = "macos")]
pub fn note(paths: &[PathBuf]) {
    use objc2_foundation::NSURL;
    let Some(all) = documents() else { return };
    for p in chosen(paths) {
        if let Some(url) = NSURL::from_file_path(p) {
            all.noteNewRecentDocumentURL(&url);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn clear() {
    if let Some(all) = documents() {
        // SAFETY: no sender is a valid argument of this action
        unsafe { all.clearRecentDocuments(None) };
    }
}

#[cfg(target_os = "macos")]
fn documents() -> Option<objc2::rc::Retained<objc2_app_kit::NSDocumentController>> {
    let main = objc2::MainThreadMarker::new()?;
    Some(objc2_app_kit::NSDocumentController::sharedDocumentController(main))
}

/// Adds the files, on a thread of its own: the shell may ask a slow disk about each. The jump list shows the ones whose type the app is registered for.
#[cfg(windows)]
pub fn note(paths: &[PathBuf]) {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{SHAddToRecentDocs, SHARD_PATHW};
    let names: Vec<Vec<u16>> = chosen(paths)
        .into_iter()
        .map(|p| p.as_os_str().encode_wide().chain([0]).collect())
        .collect();
    std::thread::spawn(move || {
        let _com = Com::start();
        for n in &names {
            // SAFETY: a path that ends with a zero and outlives the call
            unsafe { SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(n.as_ptr().cast())) };
        }
    });
}

/// Empties the list of this app only. `SHAddToRecentDocs` with nothing would empty the one of every program.
#[cfg(windows)]
pub fn clear() {
    std::thread::spawn(|| {
        let _com = Com::start();
        let _ = clear_own();
    });
}

#[cfg(windows)]
fn clear_own() -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{ApplicationDestinations, IApplicationDestinations};
    // SAFETY: COM runs on this thread (`Com`)
    unsafe {
        let own: IApplicationDestinations =
            CoCreateInstance(&ApplicationDestinations, None, CLSCTX_INPROC_SERVER)?;
        own.RemoveAllDestinations()
    }
}

/// COM on this thread for as long as the value lives.
#[cfg(windows)]
struct Com(bool);

#[cfg(windows)]
impl Com {
    fn start() -> Com {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        // SAFETY: undone in `drop`, on the same thread
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

#[cfg(windows)]
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: pairs with the start that worked
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn note(paths: &[PathBuf]) {
    let _ = chosen(paths);
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn clear() {}
