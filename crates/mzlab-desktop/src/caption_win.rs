//! Windows: the page draws the title bar, so three things of a system bar are given back here. (1) A small child window without pixels sits on the page's
//! maximise button and answers `HTMAXBUTTON`: Windows 11 then opens its Snap Layouts on it; hover, press and click go to the page (`Say`). The web view's
//! own child window takes the mouse, so the hit test of the main window is never asked: only a window above the web view can answer. (2) The system menu of the
//! window. (3) Active or not, from `WM_NCACTIVATE`. Plain Win32, no Tauri; everything here runs on the thread of the window (`caption_cmd.rs` sees to it).

use std::cell::{Cell, OnceCell};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the page is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    Over,
    Down,
    Out,
    Click,
    Active(bool),
}

/// The button in physical pixels of the client area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

struct Bar {
    parent: HWND,
    over_button: HWND,
    tell: Box<dyn Fn(Say)>,
    hover: Cell<bool>,
    pressed: Cell<bool>,
    /// From the right edge of the client area to the left edge of the button: kept while the window is resized, until the page says the new place.
    from_right: Cell<i32>,
}

thread_local! {
    static BAR: OnceCell<Bar> = const { OnceCell::new() };
}

const CLASS: PCWSTR = w!("MZLAB_MAX_BUTTON");
const SUBCLASS: usize = 0x6d7a;
/// Opens the system menu (`WPARAM` 1: at the pointer, 0: under the top left corner). A message, so the menu's own loop never runs inside a call of the web view.
const WM_CAPTION_MENU: u32 = WM_APP + 0x6d;

fn with_bar<R>(f: impl FnOnce(&Bar) -> R) -> Option<R> {
    BAR.with(|b| b.get().map(f))
}

fn point(l: LPARAM) -> POINT {
    POINT {
        x: (l.0 & 0xffff) as i16 as i32,
        y: ((l.0 >> 16) & 0xffff) as i16 as i32,
    }
}

/// Puts the button window (hidden until `place`) and the listener on the main window. Once per process.
pub fn install(parent: HWND, tell: Box<dyn Fn(Say)>) -> windows::core::Result<()> {
    if with_bar(|_| ()).is_some() {
        return Ok(());
    }
    unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(button_proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class);
        // no surface of its own (nothing to paint, nothing hidden) and still in the hit test: the pair of styles Windows Terminal uses for its tab bar
        let over_button = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP,
            CLASS,
            None,
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(module),
            None,
        )?;
        SetLayeredWindowAttributes(over_button, COLORREF(0), 255, LWA_ALPHA)?;
        let bar = Bar {
            parent,
            over_button,
            tell,
            hover: Cell::new(false),
            pressed: Cell::new(false),
            from_right: Cell::new(0),
        };
        BAR.with(|b| b.set(bar).ok());
        SetWindowSubclass(parent, Some(parent_proc), SUBCLASS, 0).ok()
    }
}

fn client_width(w: HWND) -> i32 {
    let mut r = RECT::default();
    unsafe { GetClientRect(w, &mut r) }.map_or(0, |()| r.right)
}

/// The button is at `spot`; None: it is not on the page now (full screen, a dialog over the bar).
pub fn place(spot: Option<Spot>) {
    with_bar(|b| unsafe {
        match spot.filter(|s| s.w > 0 && s.h > 0) {
            Some(s) => {
                b.from_right.set(client_width(b.parent) - s.x);
                let _ = SetWindowPos(
                    b.over_button,
                    Some(HWND_TOP),
                    s.x,
                    s.y,
                    s.w,
                    s.h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            None => {
                let _ = ShowWindow(b.over_button, SW_HIDE);
                out(b);
            }
        }
    });
}

/// Where the button window is and whether it answers as a maximise button at its centre: the start check on CI.
pub fn seen() -> Option<(Spot, bool)> {
    with_bar(|b| unsafe {
        if !IsWindowVisible(b.over_button).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(b.over_button, &mut r).ok()?;
        let mut at = POINT {
            x: r.left,
            y: r.top,
        };
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let _ = ScreenToClient(b.parent, &mut at);
        let hit = SendMessageW(b.over_button, WM_NCHITTEST, None, Some(pack(cx, cy)));
        let spot = Spot {
            x: at.x,
            y: at.y,
            w: r.right - r.left,
            h: r.bottom - r.top,
        };
        Some((spot, hit.0 == HTMAXBUTTON as isize))
    })?
}

fn pack(x: i32, y: i32) -> LPARAM {
    LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as i32 as isize)
}

/// Start check: does to the real window what a person would (`idle`, `active`, `click`, `menu`); any other word only looks.
pub fn act(what: &str) {
    with_bar(|b| unsafe {
        match what {
            "idle" | "active" => {
                let on = WPARAM((what == "active") as usize);
                SendMessageW(b.parent, WM_NCACTIVATE, Some(on), None);
            }
            "click" => {
                for m in [WM_NCLBUTTONDOWN, WM_NCLBUTTONUP] {
                    let on = WPARAM(HTMAXBUTTON as usize);
                    let _ = PostMessageW(Some(b.over_button), m, on, LPARAM(0));
                }
            }
            "menu" => ask_menu(false),
            _ => {}
        }
    });
}

/// Start check: true when the thread of the window is in a menu within two seconds; the menu is then closed. Asked from another thread.
pub fn menu_opened(window_thread: u32) -> bool {
    for _ in 0..20 {
        let mut g = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let read = unsafe { GetGUIThreadInfo(window_thread, &mut g) };
        if read.is_ok() && g.flags.contains(GUI_INMENUMODE) {
            let _ =
                unsafe { PostMessageW(Some(g.hwndMenuOwner), WM_CANCELMODE, WPARAM(0), LPARAM(0)) };
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

pub fn ask_menu(at_pointer: bool) {
    with_bar(|b| unsafe {
        let _ = PostMessageW(
            Some(b.parent),
            WM_CAPTION_MENU,
            WPARAM(at_pointer as usize),
            LPARAM(0),
        );
    });
}

fn out(b: &Bar) {
    let pressed = b.pressed.replace(false);
    if b.hover.replace(false) || pressed {
        (b.tell)(Say::Out);
    }
}

/// The top edge of a window that is not maximised resizes it, over the buttons too: those pixels go to the window below.
unsafe fn on_resize_edge(b: &Bar, y: i32) -> bool {
    unsafe {
        if IsZoomed(b.parent).as_bool() {
            return false;
        }
        let mut p = POINT { x: 0, y };
        let _ = ScreenToClient(b.parent, &mut p);
        p.y < GetSystemMetricsForDpi(SM_CYFRAME, GetDpiForWindow(b.parent))
    }
}

unsafe extern "system" fn button_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let on_max = wp.0 == HTMAXBUTTON as usize;
    let done = with_bar(|b| match m {
        WM_NCHITTEST => {
            let edge = unsafe { on_resize_edge(b, point(lp).y) };
            Some(if edge {
                HTTRANSPARENT as isize
            } else {
                HTMAXBUTTON as isize
            })
        }
        // the default handler must see the moves: the Snap Layouts start from there
        WM_NCMOUSEMOVE if on_max && !b.hover.get() => {
            b.hover.set(true);
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            let _ = unsafe { TrackMouseEvent(&mut t) };
            (b.tell)(Say::Over);
            None
        }
        WM_NCMOUSELEAVE => {
            out(b);
            None
        }
        // the default handler would draw and run the button of a system bar
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_max => {
            b.pressed.set(true);
            (b.tell)(Say::Down);
            Some(0)
        }
        WM_NCLBUTTONUP if on_max => {
            if b.pressed.replace(false) {
                (b.tell)(Say::Click);
            }
            Some(0)
        }
        WM_NCRBUTTONDOWN | WM_NCRBUTTONUP | WM_NCRBUTTONDBLCLK => Some(0),
        WM_ERASEBKGND => Some(1),
        _ => None,
    });
    match done.flatten() {
        Some(r) => LRESULT(r),
        None => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

unsafe extern "system" fn parent_proc(
    h: HWND,
    m: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match m {
        WM_NCACTIVATE => {
            with_bar(|b| (b.tell)(Say::Active(wp.0 != 0)));
        }
        WM_CAPTION_MENU => {
            unsafe { menu(h, wp.0 != 0) };
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            let _ = unsafe { RemoveWindowSubclass(h, Some(parent_proc), SUBCLASS) };
        }
        _ => {}
    }
    let r = unsafe { DefSubclassProc(h, m, wp, lp) };
    if m == WM_SIZE {
        // after the web view and the resize strip of Tauri, which goes to the top at every size
        with_bar(|b| unsafe {
            let mut now = RECT::default();
            let mut at = POINT::default();
            if GetWindowRect(b.over_button, &mut now).is_ok() {
                at.y = now.top;
                let _ = ScreenToClient(b.parent, &mut at);
            }
            let x = client_width(b.parent) - b.from_right.get();
            let _ = SetWindowPos(
                b.over_button,
                Some(HWND_TOP),
                x,
                at.y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE,
            );
        });
    }
    r
}

/// The system menu of the window, with the entries that apply now, and the command the person takes from it.
unsafe fn menu(h: HWND, at_pointer: bool) {
    unsafe {
        let menu = GetSystemMenu(h, false);
        if menu.is_invalid() {
            return;
        }
        let zoomed = IsZoomed(h).as_bool();
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let has = |s: WINDOW_STYLE| style & s.0 != 0;
        for (id, on) in [
            (SC_RESTORE, zoomed),
            (SC_MOVE, !zoomed),
            (SC_SIZE, !zoomed && has(WS_THICKFRAME)),
            (SC_MINIMIZE, has(WS_MINIMIZEBOX)),
            (SC_MAXIMIZE, !zoomed && has(WS_MAXIMIZEBOX)),
            (SC_CLOSE, true),
        ] {
            let _ = EnableMenuItem(
                menu,
                id,
                MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED },
            );
        }
        let _ = SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let mut p = POINT::default();
        let mut r = RECT::default();
        if at_pointer {
            let _ = GetCursorPos(&mut p);
        } else if GetWindowRect(h, &mut r).is_ok() {
            // where a system bar opens it: left edge, one bar height down
            p.x = if zoomed { r.left.max(0) } else { r.left };
            p.y = r.top + GetSystemMetricsForDpi(SM_CYCAPTION, GetDpiForWindow(h));
        }
        let side = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 {
            TPM_RIGHTALIGN
        } else {
            TPM_LEFTALIGN
        };
        let got = TrackPopupMenu(
            menu,
            side | TPM_TOPALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
            p.x,
            p.y,
            None,
            h,
            None,
        );
        if got.0 != 0 {
            let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(got.0 as usize), LPARAM(0));
        }
    }
}
