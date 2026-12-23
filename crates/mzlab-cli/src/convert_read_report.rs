//! The `read-report/1` of a file `mzlab-cli file convert` wrote: what its `conversion/1` and the record of the run say was read and what was not.

use mzlab_core::json::{Out, Value};
use mzlab_core::readers::report;

use crate::convert_report::{partial_of, Item, Lost};

/// The `read-report/1` of a written file: the counts of its `conversion/1` when the read was partial, else every one of its `spectra`; the notes of its head.
pub(crate) fn read_report(
    (conv, lost): (Option<&str>, Option<&Lost>),
    notes: &[Value],
    spectra: usize,
) -> String {
    let heads = lost.map_or(0, |l| l.3 as usize);
    let losses = match conv.and_then(partial_of) {
        Some((d, r, c)) => {
            mzlab_core::readers::Losses::of(d, r, crate::partial_read::static_cause(&c))
        }
        None => mzlab_core::readers::Losses::complete(spectra),
    };
    let cause = lost.map_or("", |l| l.2.as_str());
    let losses = crate::partial_read::with_heads(losses, heads, cause)
        .with_detectors(lost.map_or(0, |l| l.4 as usize));
    let mut out = Out::default();
    mzlab_core::json::write_value(
        &mut out,
        &report::build(&losses, notes, report::version_in(notes)),
    );
    out.0
}

/// The `,"read_report":{...}` member that ends the entry of a written file in the `convert/1` document (empty for any other entry).
pub(crate) fn member(item: &Item) -> String {
    let Item::Done {
        conv,
        notes,
        lost,
        spectra,
        ..
    } = item
    else {
        return String::new();
    };
    let doc = read_report((conv.as_deref(), lost.as_ref()), notes, *spectra);
    format!(",\"read_report\":{doc}")
}
