//! Where the window opens: maximised (the whole work area) on the screen it was closed on, or in full screen if closed so. The rectangle
//! under it (`window.json` of the data folder) is kept inside that screen. Pure rules, no window system: the app side is `window_keep.rs`.
//! All numbers are physical pixels; `scale` turns the logical sizes (minimum, first start) into them.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// The smallest window, in logical pixels (the same numbers the builder gets).
pub const MIN: (f64, f64) = (500.0, 400.0);
/// The largest first window, in logical pixels.
const FIRST_MAX: (f64, f64) = (1400.0, 900.0);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.w)
    }
    fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.h)
    }
    /// Width and height of the part shared with `o` (0 when apart).
    fn shared(&self, o: &Rect) -> (i64, i64) {
        let w = self.right().min(o.right()) - i64::from(self.x.max(o.x));
        let h = self.bottom().min(o.bottom()) - i64::from(self.y.max(o.y));
        (w.max(0), h.max(0))
    }
    /// Squared distance between the centres: only to choose the nearest screen.
    fn apart(&self, o: &Rect) -> i64 {
        let dx =
            (i64::from(self.x) * 2 + i64::from(self.w)) - (i64::from(o.x) * 2 + i64::from(o.w));
        let dy =
            (i64::from(self.y) * 2 + i64::from(self.h)) - (i64::from(o.y) * 2 + i64::from(o.h));
        dx * dx + dy * dy
    }
}

/// A screen: its work area (without task bar, dock, menu bar) and its scale factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub work: Rect,
    pub scale: f64,
}

/// What is kept between two runs. `normal` is the size under a maximised or full-screen window; `maximized` is read by older builds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub normal: Rect,
    pub scale: f64,
    pub maximized: bool,
    pub fullscreen: bool,
}

/// What the builder is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub rect: Rect,
    pub scale: f64,
    pub maximized: bool,
    pub fullscreen: bool,
}

fn px(logical: f64, scale: f64) -> u32 {
    (logical * scale).round().max(1.0) as u32
}

/// Under the maximised first start: 80 % of the work area, at most 1400 x 900, never under the minimum unless the screen itself is smaller; centred.
fn first(s: &Screen) -> Rect {
    let side = |work: u32, min: f64, max: f64| {
        let want = (f64::from(work) * 0.8).round() as u32;
        want.clamp(px(min, s.scale), px(max, s.scale)).min(work)
    };
    let w = side(s.work.w, MIN.0, FIRST_MAX.0);
    let h = side(s.work.h, MIN.1, FIRST_MAX.1);
    Rect {
        x: s.work.x + ((s.work.w - w) / 2) as i32,
        y: s.work.y + ((s.work.h - h) / 2) as i32,
        w,
        h,
    }
}

/// The screen that shows most of `r`; when none shows any of it, the nearest one.
pub fn home<'a>(r: &Rect, screens: &'a [Screen]) -> Option<&'a Screen> {
    let area = |s: &&Screen| {
        let (w, h) = r.shared(&s.work);
        w * h
    };
    let best = screens.iter().max_by_key(area)?;
    if area(&best) > 0 {
        return Some(best);
    }
    screens.iter().min_by_key(|s| r.apart(&s.work))
}

/// Whether a window seen at `r` fills the work area of `s`: no edge more than 4 logical pixels outside it, none more than 12 inside
/// (a hidden task bar keeps a line for itself, macOS can leave a margin).
pub fn fills(r: &Rect, s: &Screen) -> bool {
    let w = &s.work;
    let inside = [
        i64::from(r.x) - i64::from(w.x),
        i64::from(r.y) - i64::from(w.y),
        w.right() - r.right(),
        w.bottom() - r.bottom(),
    ];
    inside
        .iter()
        .all(|d| (-4.0 * s.scale..=12.0 * s.scale).contains(&(*d as f64)))
}

/// Where the window opens. `screens[0]` is the primary one; with no screen known the saved rectangle is used as it is.
pub fn place(saved: Option<&Saved>, screens: &[Screen]) -> Option<Place> {
    let Some(sv) = saved else {
        let s = screens.first()?;
        // the first start fills the screen (maximised, not full screen); `first` is the size it has once restored
        return Some(Place {
            rect: first(s),
            scale: s.scale,
            maximized: true,
            fullscreen: false,
        });
    };
    let mut rect = sv.normal;
    let mut scale = sv.scale;
    if let Some(s) = home(&rect, screens) {
        // the screen changed its scale (or the window lands on another one): the same logical size
        if sv.scale > 0.0 && (s.scale - sv.scale).abs() > 1e-6 {
            rect.w = px(f64::from(rect.w) / sv.scale, s.scale);
            rect.h = px(f64::from(rect.h) / sv.scale, s.scale);
        }
        scale = s.scale;
        rect.w = rect.w.max(px(MIN.0, scale)).min(s.work.w);
        rect.h = rect.h.max(px(MIN.1, scale)).min(s.work.h);
        // all of it on the screen: what the restore button gives back is never cut
        let fit = |at: i32, len: u32, from: i32, room: u32| {
            let last = i64::from(from) + i64::from(room) - i64::from(len);
            i64::from(at).clamp(i64::from(from), last.max(i64::from(from))) as i32
        };
        rect.x = fit(rect.x, rect.w, s.work.x, s.work.w);
        rect.y = fit(rect.y, rect.h, s.work.y, s.work.h);
    }
    Some(Place {
        rect,
        scale,
        maximized: !sv.fullscreen,
        fullscreen: sv.fullscreen,
    })
}

/// What the window says about itself at a move or a resize.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub rect: Rect,
    pub scale: f64,
    pub maximized: bool,
    pub fullscreen: bool,
    pub minimized: bool,
}

/// The new state to keep. A maximised, full-screen or minimised window keeps the normal rectangle it had; so does a rectangle that
/// fills a whole work area, because some window systems report the new size before the «maximised» flag.
pub fn note(old: Option<&Saved>, seen: &Seen, screens: &[Screen]) -> Option<Saved> {
    // Windows parks a minimised window at -32000
    if seen.minimized || seen.rect.x <= -30000 {
        return old.copied();
    }
    let fills = screens
        .iter()
        .any(|s| seen.rect.w >= s.work.w && seen.rect.h >= s.work.h);
    if seen.maximized || seen.fullscreen || fills {
        let mut kept = *old?;
        kept.maximized = seen.maximized || (fills && !seen.fullscreen);
        kept.fullscreen = seen.fullscreen;
        // moved to another screen while filling it: the next start opens there
        if let Some(s) = home(&seen.rect, screens)
            && home(&kept.normal, screens) != Some(s)
        {
            kept.normal = first(s);
            kept.scale = s.scale;
        }
        return Some(kept);
    }
    Some(Saved {
        normal: seen.rect,
        scale: seen.scale,
        maximized: false,
        fullscreen: false,
    })
}

const FILE: &str = "window.json";

/// The kept state; `None` at the first start or when the file is damaged (then the first-start rule applies).
pub fn read(data_dir: &Path) -> Option<Saved> {
    let sv: Saved = serde_json::from_str(&fs::read_to_string(data_dir.join(FILE)).ok()?).ok()?;
    (sv.normal.w > 0 && sv.normal.h > 0 && sv.scale.is_finite() && sv.scale > 0.0).then_some(sv)
}

/// Written beside and renamed: a crash in the middle leaves the old file.
pub fn write(data_dir: &Path, sv: &Saved) -> std::io::Result<()> {
    let tmp = data_dir.join("window.json.part");
    fs::write(&tmp, serde_json::to_vec(sv)?)?;
    fs::rename(&tmp, data_dir.join(FILE))
}

#[cfg(test)]
#[path = "window_state_tests.rs"]
mod tests;
