//! What the program says on stderr. The `eprintln!` of the standard library panics when stderr cannot be written (its reader went away, as in
//! `2>&1 | head`, or the disk under a redirection is full): a long run would stop half way for a line of progress. These two macros take the
//! name of the standard ones in the whole crate and drop the line instead. The unit tests keep the standard ones, whose text the test runner captures.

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
