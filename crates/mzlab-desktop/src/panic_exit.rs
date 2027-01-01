//! The app is built with `panic = "unwind"` (`[profile.desktop]`): on macOS the web view library catches the exceptions of the system (a page that
//! reloads while an answer is on its way), and objc2 can catch them only in such a build; with "abort" the whole app ended.
//! The packages of Linux and Windows have nothing to catch and are built with "abort" (`desktop.yml`).
//! A panic of our own code still ends the process, as in every other release build: nothing goes on with half-written state.

/// Every panic leaves a note (`crash_note.rs`), says the same text on stderr and ends the process: the default hook is not called, its message can
/// hold a path or a value of the user. `mzlab cli` puts its own hook over this one.
pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        let said = crate::crash_note::panicked(info.payload(), info.location());
        eprintln!("mzlab: {said}");
        std::process::abort();
    }));
}
