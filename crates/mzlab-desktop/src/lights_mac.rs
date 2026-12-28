//! macOS: keeps the three window buttons on the line of the page's header (`lights.rs` has the numbers, `shim/mac-lights.js` measures the line).
//! The system lays its title bar out again whenever it likes (a new size, title, theme, key window, the end of full screen) and puts the lights back
//! in its own corner, so the app listens to their frame as well and moves them again within the same turn, before anything is drawn.

use mzlab_desktop::lights;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, ClassType};
use objc2_foundation::{NSPoint, NSRect, NSString};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::channel;
use tauri::WebviewWindow;

/// `NSWindowStyleMaskFullScreen`
const FULL_SCREEN: usize = 1 << 14;
/// Closer than this (points) is the same place.
const SAME: f64 = 0.25;

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and there is no Drop
    #[unsafe(super(NSObject))]
    #[name = "MzlabLights"]
    struct Listener;

    impl Listener {
        #[unsafe(method(mzlabLights:))]
        fn moved(&self, _note: *mut AnyObject) {
            again();
        }
    }
);

struct Kept {
    window: Retained<AnyObject>,
    listener: Retained<Listener>,
    /// The line of the header, in points under the top of the window.
    y: f64,
    /// The first light and the bar that holds them, as last listened to: the system can build new ones.
    heard: Option<[Retained<AnyObject>; 2]>,
    moves: u32,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
    /// True while the lights are being moved: their own notes are not news.
    static BUSY: Cell<bool> = const { Cell::new(false) };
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
        let (step, light) = put(window, Some(y))?;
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

/// The system moved something: the lights go back to the line.
fn again() {
    let window = KEPT.with(|k| Some(k.try_borrow().ok()?.as_ref()?.window.clone()));
    if let Some(w) = window {
        put(&w, None);
    }
}

/// Puts the lights on the line (a new one with `y`): their step and size, None in full screen (the system shows them in a bar of its own).
fn put(window: &AnyObject, y: Option<f64>) -> Option<(f64, f64)> {
    if BUSY.replace(true) {
        return None;
    }
    let out = KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let kept = k.get_or_insert_with(|| Kept::new(window));
        kept.y = y.unwrap_or(kept.y);
        // SAFETY: getters and setters of AppKit on the main thread, on the views the window has now
        unsafe { kept.place() }
    });
    BUSY.set(false);
    out
}

/// The close, minimise and zoom buttons.
unsafe fn buttons(window: &AnyObject) -> Option<[&AnyObject; 3]> {
    let one = |i: usize| -> Option<&AnyObject> {
        let b: *const AnyObject = msg_send![window, standardWindowButton: i];
        b.as_ref()
    };
    Some([one(0)?, one(1)?, one(2)?])
}

unsafe fn above(view: &AnyObject) -> Option<&AnyObject> {
    let v: *const AnyObject = msg_send![view, superview];
    v.as_ref()
}

impl Kept {
    fn new(window: &AnyObject) -> Kept {
        // SAFETY: plain notes of the window; the listener lives as long as the app
        unsafe {
            let listener: Retained<Listener> = msg_send![Listener::class(), new];
            for name in [
                "NSWindowDidResizeNotification",
                "NSWindowDidEndLiveResizeNotification",
                "NSWindowDidExitFullScreenNotification",
                "NSWindowDidBecomeKeyNotification",
                "NSWindowDidResignKeyNotification",
                "NSWindowDidChangeBackingPropertiesNotification",
            ] {
                listen(&listener, name, window);
            }
            let window: Retained<AnyObject> = msg_send![window, self];
            Kept {
                window,
                listener,
                y: lights::FIRST,
                heard: None,
                moves: 0,
            }
        }
    }

    unsafe fn place(&mut self) -> Option<(f64, f64)> {
        let window = self.window.clone();
        let mask: usize = msg_send![&*window, styleMask];
        if mask & FULL_SCREEN != 0 {
            return None;
        }
        let all = buttons(&window)?;
        let bar = above(all[0])?;
        let holder = above(bar)?;
        self.hear([all[0], holder]);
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

    /// Listens to the frames of the views the window has now.
    unsafe fn hear(&mut self, views: [&AnyObject; 2]) {
        let same = |old: &[Retained<AnyObject>; 2]| {
            old.iter().zip(views).all(|(a, b)| std::ptr::eq(&**a, b))
        };
        if self.heard.as_ref().is_some_and(same) {
            return;
        }
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        let name = NSString::from_str(FRAME);
        for old in self.heard.iter().flatten() {
            let _: () =
                msg_send![&*center, removeObserver: &*self.listener, name: &*name, object: &**old];
        }
        for v in views {
            let _: () = msg_send![v, setPostsFrameChangedNotifications: true];
            listen(&self.listener, FRAME, v);
        }
        self.heard = Some(views.map(|v| msg_send![v, self]));
    }
}

const FRAME: &str = "NSViewFrameDidChangeNotification";

unsafe fn listen(to: &Listener, name: &str, of: &AnyObject) {
    let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
    let name = NSString::from_str(name);
    let _: () = msg_send![&*center, addObserver: to, selector: sel!(mzlabLights:), name: &*name, object: of];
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
