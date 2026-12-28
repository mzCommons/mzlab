//! macOS: keeps the three window buttons on the line of the page's header (`lights.rs` has the numbers, `shim/mac-lights.js` measures the line).
//! The system lays its title bar out again whenever it likes (a new title, size, theme, the end of full screen) and puts the lights back in its own
//! corner, not always with a note. So the app looks at them at the end of each turn of the main loop and moves them again before that turn is drawn.

use mzlab_desktop::lights;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSPoint, NSRect};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::mpsc::channel;
use tauri::WebviewWindow;

/// `NSWindowStyleMaskFullScreen`
const FULL_SCREEN: usize = 1 << 14;
/// Closer than this (points) is the same place.
const SAME: f64 = 0.25;

/// `kCFRunLoopBeforeWaiting`: the turn is over.
const BEFORE_WAITING: usize = 1 << 5;
/// Core Animation hands the drawing of the turn over at 2,000,000. The first look comes before it, so the system's corner is never seen; the
/// second one is for a layout made while drawing.
const LOOKS: [isize; 2] = [1_999_000, 2_100_000];

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFRunLoopGetMain() -> *const c_void;
    fn CFRunLoopAddObserver(rl: *const c_void, observer: *const c_void, mode: *const c_void);
    fn CFRunLoopObserverCreate(
        allocator: *const c_void,
        activities: usize,
        repeats: u8,
        order: isize,
        callout: extern "C" fn(*const c_void, usize, *mut c_void),
        context: *const c_void,
    ) -> *const c_void;
}

extern "C" fn turn_ends(_observer: *const c_void, _activity: usize, _info: *mut c_void) {
    KEPT.with(|k| {
        // borrowed already: the lights are being moved right now
        if let Some(kept) = k.try_borrow_mut().ok().as_mut().and_then(|k| k.as_mut()) {
            // SAFETY: getters and setters of AppKit on the main thread, on the views the window has now
            unsafe { kept.place() };
        }
    });
}

struct Kept {
    window: Retained<AnyObject>,
    /// The line of the header, in points under the top of the window.
    y: f64,
    moves: u32,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// Once the window exists, before it is drawn.
pub fn start(win: &WebviewWindow) {
    let _ = ask(win, None);
}

/// On the main thread (`with_webview`): the line of the page, or the usual one with no page yet.
pub fn ask(win: &WebviewWindow, css: Option<f64>) -> Option<f64> {
    if std::env::var_os("MZLAB_LIGHTS_OLD").is_some() {
        return None;
    }
    with(win, move |window, zoom| {
        let y = lights::line(css.unwrap_or(lights::FIRST), zoom)?;
        let (step, light) = put(window, y)?;
        Some(lights::end(step, light, zoom))
    })?
}

fn with<T: Send + 'static>(
    win: &WebviewWindow,
    f: impl FnOnce(&AnyObject, f64) -> T + Send + 'static,
) -> Option<T> {
    let (say, hear) = channel();
    win.with_webview(move |w| {
        // SAFETY: the window library hands the live WKWebView and NSWindow over, on the main thread
        unsafe {
            let page = w.inner() as *const AnyObject;
            let window = w.ns_window() as *const AnyObject;
            if let (Some(page), Some(window)) = (page.as_ref(), window.as_ref()) {
                let zoom: f64 = msg_send![page, pageZoom];
                let _ = say.send(f(window, zoom));
            }
        }
    })
    .ok()?;
    hear.recv().ok()
}

/// Puts the lights on a new line: their step and size, None in full screen (the system shows them in a bar of its own).
fn put(window: &AnyObject, y: f64) -> Option<(f64, f64)> {
    KEPT.with(|k| {
        let mut k = k.try_borrow_mut().ok()?;
        let kept = k.get_or_insert_with(|| Kept::new(window));
        kept.y = y;
        // SAFETY: as in `turn_ends`
        unsafe { kept.place() }
    })
}

/// The close, minimise and zoom buttons.
unsafe fn buttons(window: &AnyObject) -> Option<[&AnyObject; 3]> {
    // SAFETY: the caller is on the main thread with live views
    unsafe {
        let one = |i: usize| -> Option<&AnyObject> {
            let b: *const AnyObject = msg_send![window, standardWindowButton: i];
            b.as_ref()
        };
        Some([one(0)?, one(1)?, one(2)?])
    }
}

unsafe fn above(view: &AnyObject) -> Option<&AnyObject> {
    // SAFETY: the caller is on the main thread with live views
    unsafe {
        let v: *const AnyObject = msg_send![view, superview];
        v.as_ref()
    }
}

impl Kept {
    fn new(window: &AnyObject) -> Kept {
        // SAFETY: plain calls of Core Foundation with a function that lives as long as the app; the window is kept alive
        unsafe {
            for order in LOOKS {
                let none = std::ptr::null();
                let look = CFRunLoopObserverCreate(none, BEFORE_WAITING, 1, order, turn_ends, none);
                CFRunLoopAddObserver(CFRunLoopGetMain(), look, kCFRunLoopCommonModes);
            }
            Kept {
                window: msg_send![window, self],
                y: lights::FIRST,
                moves: 0,
            }
        }
    }

    unsafe fn place(&mut self) -> Option<(f64, f64)> {
        // SAFETY: the caller is on the main thread with live views
        unsafe {
            let window = self.window.clone();
            let mask: usize = msg_send![&*window, styleMask];
            if mask & FULL_SCREEN != 0 {
                return None;
            }
            let all = buttons(&window)?;
            let bar = above(all[0])?;
            let holder = above(bar)?;
            let win: NSRect = msg_send![&*window, frame];
            let [first, second] = [all[0], all[1]].map(|b| {
                let f: NSRect = msg_send![b, frame];
                f
            });
            let (light, step) = (first.size, second.origin.x - first.origin.x);
            // the bar first: a light outside it is not drawn and takes no click
            let tall = lights::bar(self.y, light.height);
            let mut h: NSRect = msg_send![holder, frame];
            if (h.size.height - tall).abs() > SAME
                || (h.origin.y - (win.size.height - tall)).abs() > SAME
            {
                h.size.height = tall;
                h.origin.y = win.size.height - tall;
                let _: () = msg_send![holder, setFrame: h];
                self.moves += 1;
            }
            for (i, b) in all.into_iter().enumerate() {
                let now: NSRect = msg_send![b, frame];
                let middle = NSPoint::new(
                    lights::left(i, step) + light.width / 2.0,
                    win.size.height - self.y,
                );
                let at: NSPoint =
                    msg_send![bar, convertPoint: middle, fromView: std::ptr::null::<AnyObject>()];
                let to = NSPoint::new(at.x - light.width / 2.0, at.y - light.height / 2.0);
                if (now.origin.x - to.x).abs() > SAME || (now.origin.y - to.y).abs() > SAME {
                    let _: () = msg_send![b, setFrameOrigin: to];
                    self.moves += 1;
                }
            }
            Some((step, light.width))
        }
    }
}

pub fn look(win: &WebviewWindow) -> serde_json::Value {
    with(win, |window, zoom| {
        // SAFETY: getters of AppKit on the main thread
        let at = unsafe {
            let frame: NSRect = msg_send![window, frame];
            buttons(window).map(|all| {
                all.map(|b| {
                    let r: NSRect = msg_send![b, bounds];
                    let r: NSRect =
                        msg_send![b, convertRect: r, toView: std::ptr::null::<AnyObject>()];
                    [
                        (r.origin.x + r.size.width / 2.0) / zoom,
                        (frame.size.height - r.origin.y - r.size.height / 2.0) / zoom,
                    ]
                })
            })
        };
        let moves = KEPT.with(|k| k.borrow().as_ref().map_or(0, |k| k.moves));
        serde_json::json!({ "at": at, "zoom": zoom, "moves": moves })
    })
    .unwrap_or_default()
}
