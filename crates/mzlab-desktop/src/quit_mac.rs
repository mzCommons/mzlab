//! macOS: a quit that the system asks for (Dock, AppleEvent, log out). The window library answers no `applicationShouldTerminate:`, so the app ended at
//! once and the questions of `quit_guard.rs` were never asked. This adds the method to its delegate: with something to lose the quit is refused and
//! the page asks; its «go on» closes the window, which ends the app. With nothing to lose the app ends as before (a log out is not held).

use std::sync::OnceLock;

use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{class, ffi, msg_send, sel};
use tauri::{AppHandle, Manager};

/// `NSApplicationTerminateReply`
const CANCEL: usize = 0;
const NOW: usize = 1;

static APP: OnceLock<AppHandle> = OnceLock::new();

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    let Some(app) = APP.get() else { return NOW };
    if !super::quit_guard::ask_on_quit(app) {
        return NOW;
    }
    // the question is in the page: a hidden or minimised window would leave it unseen
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    CANCEL
}

/// On the main thread, once the window library has set its delegate. False: the method is not there and a quit of the system asks nothing.
pub fn install(app: &AppHandle) -> bool {
    let _ = APP.set(app.clone());
    // SAFETY: plain getters of AppKit on the main thread; the function has the signature that the type string declares (NSUInteger, self, _cmd, id)
    unsafe {
        let ns: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![ns, delegate];
        let Some(it) = delegate.as_ref() else {
            return false;
        };
        let class: *const AnyClass = it.class();
        let f: extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
        let imp: Imp = std::mem::transmute(f);
        let name = sel!(applicationShouldTerminate:);
        let added: Bool = ffi::class_addMethod(class.cast_mut(), name, imp, c"Q@:@".as_ptr());
        added.as_bool()
    }
}
