//! What the program says on stderr. The `eprintln!` of the standard library panics when stderr cannot be written (its reader went away, as in
//! `2>&1 | head`, or the disk under a redirection is full): a long run would stop half way for a line of progress. These two macros take the
//! name of the standard ones in the whole crate and drop the line instead. The unit tests keep the standard ones, whose text the test runner captures.

use crate::Outcome;
use std::io::{Error, ErrorKind};

/// Writes `text` on stderr; a line that cannot be written is dropped, never a reason to stop.
pub fn put(text: std::fmt::Arguments) {
    let _ = std::io::Write::write_fmt(&mut std::io::stderr(), text);
}

#[cfg(not(test))]
macro_rules! eprint {
    ($($t:tt)*) => { $crate::stderr::put(format_args!($($t)*)) };
}

#[cfg(not(test))]
macro_rules! eprintln {
    () => { $crate::stderr::put(format_args!("\n")) };
    ($($t:tt)*) => { $crate::stderr::put(format_args!("{}\n", format_args!($($t)*))) };
}

/// What to say of a standard output that could not be written; nothing for a reader that stopped early.
pub(crate) fn lost_text(e: &Error) -> Option<String> {
    (e.kind() != ErrorKind::BrokenPipe)
        .then(|| format!("error: the standard output could not be written ({e})\n"))
}

/// `o` after a command wrote its lines on the standard output while it ran: a loss is told and makes a good run exit 6, as in `write_stdout`.
pub(crate) fn after_lines(mut o: Outcome, lost: Option<Error>) -> Outcome {
    if let Some(t) = lost.as_ref().and_then(lost_text) {
        o.stderr = t + &o.stderr;
        o.code = if o.code == 0 {
            crate::exit::OUTPUT
        } else {
            o.code
        };
    }
    o
}
