//! The process that draws the page can end while the app and its engine go on: memory, a graphics driver, the system. The window then keeps a dead
//! picture, and its buttons are part of the page, so it cannot even be closed. What to do then, with no window system; the hooks are in `view_lost_app.rs`.

use std::time::{Duration, Instant};

/// Ends closer to each other than this count as one trouble.
const SPAN: Duration = Duration::from_secs(120);
/// An app that lost its whole web view this soon would lose it again after a restart.
const YOUNG: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Act {
    /// load the page again: the engine still has the files
    Reload,
    /// the same without the graphics card, the usual cause of a page that ends twice in a row
    ReloadPlain,
    /// it does not hold: say so and close
    GiveUp,
}

/// The recent ends of the page's process.
#[derive(Default)]
pub struct Ends(Vec<Instant>);

impl Ends {
    pub const fn new() -> Ends {
        Ends(Vec::new())
    }

    /// The page's process ended at `now`.
    pub fn page(&mut self, now: Instant) -> Act {
        self.0.retain(|t| now.duration_since(*t) < SPAN);
        self.0.push(now);
        match self.0.len() {
            1 => Act::Reload,
            2 => Act::ReloadPlain,
            _ => Act::GiveUp,
        }
    }
}

/// Windows: the browser process ended and took the web view with it, only a new start of the app gives another. False: it would end again.
pub fn restarts(alive: Duration) -> bool {
    alive >= YOUNG
}

#[cfg(test)]
#[path = "view_lost_tests.rs"]
mod tests;
