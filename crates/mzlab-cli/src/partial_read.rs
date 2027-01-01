//! A partial read, said the same way by every reading command: the index build records what the reader left out (`Losses`), `finish` turns it into
//! exit 3 for the commands of `PARTIAL`, and `file info` writes it as the `partial` key of the sample. A cached index keeps it in a small sidecar.

use std::cell::RefCell;
use std::path::Path;

use mzlab_core::json::Value;
use mzlab_core::readers::Losses;

/// The commands that read a sample and exit 3 when it was read only in part (the answer stays whole on stdout).
pub(crate) const PARTIAL: &[&str] = &[
    "file info",
    "file items",
    "file index",
    "file channels",
    "trace chrom",
    "trace xic",
    "spectrum get",
    "spectrum list",
    "lib default",
    "peak table",
    "peak qc",
    "quant targets",
];

/// What one read left out, with the stderr line that says it and whether that line was already printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Partial {
    pub declared: usize,
    pub read: usize,
    pub cause: String,
    pub losses: Losses,
    pub message: String,
    pub printed: bool,
}

thread_local! {
    static SEEN: RefCell<Vec<Partial>> = const { RefCell::new(Vec::new()) };
    static COLUMN: RefCell<Option<String>> = const { RefCell::new(None) };
    static TOLD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// `f` with the lines of a read in part naming the file `column`: a file that has the name of an earlier one is told apart by its folder, as in the
/// columns of the table.
pub(crate) fn as_column<T>(column: Option<&str>, f: impl FnOnce() -> T) -> T {
    let before = COLUMN.with(|c| c.replace(column.map(str::to_string)));
    let made = f();
    COLUMN.with(|c| *c.borrow_mut() = before);
    made
}

/// `f` as a job of a run, on whatever thread it is: its lines name the file `column`, and those in `told` (said before the run) are not said again.
pub(crate) fn in_job<T>(column: &str, told: &[String], f: impl FnOnce() -> T) -> T {
    let before = TOLD.with(|t| t.replace(told.to_vec()));
    let made = as_column(Some(column), f);
    TOLD.with(|t| *t.borrow_mut() = before);
    made
}

/// Says the line of a read in part, unless the run this job belongs to has said it.
pub(crate) fn say_once(message: &str) {
    if !TOLD.with(|t| t.borrow().iter().any(|m| m == message)) {
        crate::said::say(message);
    }
}

/// The name a line of a read in part gives the file `name`.
pub(crate) fn said_name(name: &str) -> String {
    COLUMN
        .with(|c| c.borrow().clone())
        .unwrap_or_else(|| name.to_string())
}

/// Records the read of `name` when it was partial; `printed` tells that `Losses::report` already went to stderr.
pub(crate) fn record(name: &str, lost: &Losses, printed: bool) {
    // a read that lost nothing (only the width notice) is not a partial read: exit 0
    if !lost.partial() {
        return;
    }
    if let Some(message) = lost.report(Path::new(&said_name(name))) {
        add(Partial {
            declared: lost.declared,
            read: lost.read,
            cause: lost.cause.to_string(),
            losses: *lost,
            message,
            printed,
        });
    }
}

/// Records a file of several that gave nothing: `cause` is the key of its error, `text` its sentence.
pub(crate) fn record_unread(name: &str, cause: &str, text: &str) {
    let text = if text.contains(name) {
        text.to_string()
    } else {
        format!("{name}: {text}")
    };
    add(Partial {
        declared: 0,
        read: 0,
        cause: cause.to_string(),
        losses: Losses::complete(0),
        message: text,
        printed: false,
    });
}

fn add(p: Partial) {
    SEEN.with(|s| s.borrow_mut().push(p));
}

/// The lines of the partial reads this command has recorded so far.
pub(crate) fn said_lines() -> Vec<String> {
    SEEN.with(|s| s.borrow().iter().map(|p| p.message.clone()).collect())
}

/// How many partial reads this thread has recorded so far.
pub(crate) fn count() -> usize {
    SEEN.with(|s| s.borrow().len())
}

/// The partial reads recorded after the first `n`.
pub(crate) fn since(n: usize) -> Vec<Partial> {
    SEEN.with(|s| s.borrow().iter().skip(n).cloned().collect())
}

/// Takes the partial reads recorded after the first `n` out of this thread: a pass on a pool gives them back to the thread that answers.
pub(crate) fn take(n: usize) -> Vec<Partial> {
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        let n = n.min(s.len());
        s.split_off(n)
    })
}

/// Records partial reads that another thread took (`take`).
pub(crate) fn give(list: Vec<Partial>) {
    SEEN.with(|s| s.borrow_mut().extend(list));
}

/// The `partial` member of a sample of `file_info/1`: `{declared, read, cause}`.
pub(crate) fn json(p: &Partial) -> String {
    format!("\"partial\":{{{}}}", fields(p))
}

/// What a partial read left out, as JSON members.
pub(crate) fn fields(p: &Partial) -> String {
    format!(
        "\"declared\":{},\"read\":{},\"cause\":{}",
        p.declared,
        p.read,
        crate::extract::jstr(&p.cause)
    )
}

/// Says what no reader has printed yet, for every command: numbers from a file read in part never come without the line (`features` and `estimate` too,
/// and on a cached index). A successful answer of a command of `PARTIAL` also exits 3; the others keep their exit code. The records of the thread are
/// always cleared.
pub(crate) fn finish(command: &str, o: &mut crate::Outcome) {
    let seen = since(0);
    SEEN.with(|s| s.borrow_mut().clear());
    for p in seen.iter().filter(|p| !p.printed) {
        o.stderr += &format!("warning: {}\n", p.message);
    }
    if o.code == 0 && PARTIAL.contains(&command) && !seen.is_empty() {
        o.code = 3;
    }
}

/// What the record beside a cache entry says: the read was whole (`partial` is `None`) or partial.
pub(crate) struct Known {
    pub partial: Option<Partial>,
}

/// The text of the record beside a cache entry: `complete`, or the counts, cause and line of a partial read.
pub(crate) fn to_text(p: Option<&Partial>) -> String {
    match p {
        None => "complete\n".to_string(),
        // counts and cause only: the line is made again with the name of the file read now, never with the one that built the entry. A fourth line
        // keeps the damaged chromatograms and headers, the lost detectors and the damaged archive members that a read of whole spectra can still have.
        Some(p) => {
            let l = &p.losses;
            let more = if l.members > 0 {
                format!("{} {} {} {}\n", l.traces, l.headers, l.detectors, l.members)
            } else if l.detectors > 0 {
                format!("{} {} {}\n", l.traces, l.headers, l.detectors)
            } else if l.traces + l.headers > 0 {
                format!("{} {}\n", l.traces, l.headers)
            } else {
                String::new()
            };
            format!("{}\n{}\n{}\n{more}", p.declared, p.read, p.cause)
        }
    }
}

/// The record of a cache entry; `None` when the text is none of the two forms.
pub(crate) fn from_text(t: &str) -> Option<Known> {
    if t == "complete\n" {
        return Some(Known { partial: None });
    }
    let mut l = t.lines();
    let (declared, read): (usize, usize) = (l.next()?.parse().ok()?, l.next()?.parse().ok()?);
    let cause = l.next()?.to_string();
    // the third and the fourth number are there only when a detector is lost or an archive member is damaged
    let mut more = [0usize; 4];
    if let Some(t) = l.next() {
        for (k, x) in t.split(' ').enumerate() {
            *more.get_mut(k)? = x.parse().ok()?;
        }
    }
    let [traces, headers, detectors, members] = more;
    let mut losses = Losses::of(declared, read, static_cause(&cause));
    if traces > 0 {
        // every spectrum may be read: the damage is of the chromatograms alone
        (losses.traces, losses.cause) = (traces, static_cause(&cause));
    }
    Some(Known {
        partial: Some(Partial {
            declared,
            read,
            losses: with_heads(losses, headers, &cause)
                .with_detectors(detectors)
                .with_members(members, static_cause(&cause)),
            cause,
            message: String::new(),
            printed: false,
        }),
    })
}

/// `l` with its `headers` damaged headers, for the cause the read named (a run header made again and a recalibration not used keep their own when no item is missing).
pub(crate) fn with_heads(l: Losses, headers: usize, cause: &str) -> Losses {
    if cause == mzlab_core::readers::WIFF_NO_MASSES {
        return l.with_unnamed(headers);
    }
    let l = match cause {
        mzlab_core::readers::AGILENT_MASS_CAL if headers > 0 => {
            l.with_other_mz(mzlab_core::readers::AGILENT_MASS_CAL)
        }
        mzlab_core::readers::SETTINGS_CUT => l.with_settings_cut(headers > 0),
        mzlab_core::readers::START_DAMAGED => l.with_start_damaged(headers > 0),
        mzlab_core::readers::CUT_UNKNOWN => l.with_cut_unknown(headers > 0),
        mzlab_core::readers::TRAILER_LOST if headers > 0 => {
            l.with_other_mz(mzlab_core::readers::TRAILER_LOST)
        }
        mzlab_core::readers::NO_INDEX if headers > 0 => {
            l.with_other_mz(mzlab_core::readers::NO_INDEX)
        }
        _ => l.with_headers(headers),
    };
    l.with_rebuilt_header(cause == mzlab_core::readers::HEADER_REBUILT)
        .with_lost_recalibration(cause == mzlab_core::readers::BRUKER_RECALIBRATION)
}

/// What the warning line says of `heads` scans with a damaged header: of a calibration or a file that lost a part, what that is instead.
pub(crate) fn heads_said(cause: &str, heads: u32) -> String {
    match mzlab_core::readers::other_mz_words(cause) {
        _ if cause == mzlab_core::readers::TRAILER_LOST => ", without their scan trailer".into(),
        _ if cause == mzlab_core::readers::NO_INDEX => {
            ", points only: no times, MS levels or precursors".into()
        }
        Some(said) => said.into(),
        None if heads > 0 && cause.starts_with("warn.wiff.") => {
            format!(", {heads} transitions without masses")
        }
        None if heads > 0 => format!(", {heads} with a damaged header"),
        None => String::new(),
    }
}

/// The partial read an index (`source.lost`) or a run record states as `{declared, read, cause, ...}` (`Losses::note`); `None` for any other note.
pub(crate) fn from_note(note: &Value) -> Option<Partial> {
    let n = |k: &str| note.get(k).and_then(Value::f64).unwrap_or(0.0);
    let cause = note.get("cause").and_then(Value::str)?;
    // the text of the record beside a cache entry, which reads back as the same loss
    let record = format!(
        "{}\n{}\n{cause}\n{} {} {} {}\n",
        n("declared"),
        n("read"),
        n("traces"),
        n("headers"),
        n("detectors"),
        n("members")
    );
    from_text(&record)?.partial
}

/// The catalogue constant a cause text stands for (`Losses` keeps a `&'static str`); an unknown cause reads as a cut file. The list is the one of the
/// readers (`cause_key`): a cause missing here would read back from a cached index as another cause than the first read named.
pub(crate) fn static_cause(c: &str) -> &'static str {
    mzlab_core::readers::cause_key(c).unwrap_or(mzlab_core::readers::TRUNCATED)
}

/// Makes `p` the partial read of this command (an index served from the cache). `at_build`: the build of this index says its line itself (an mzML), for
/// every command, so it is said here too; any other line waits for `finish`, as after a build.
pub(crate) fn restore(mut p: Partial, name: &str, at_build: bool) {
    // the line of the first read: the same words for the same file
    p.message = p
        .losses
        .report(Path::new(&said_name(name)))
        .unwrap_or_default();
    if at_build {
        crate::said::say(&p.message);
        p.printed = true;
    }
    add(p);
}
