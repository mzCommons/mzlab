//! What an mzML says of the run it was written from. Its `mzLab conversion/1` record keeps the losses of that read, and the file itself reads whole (the
//! scans left out are rows with no points, or are not there): without the record an incomplete run would open as a complete one.

use super::{
    cause_key, other_mz_words, Losses, AGILENT_NO_PEAKS, AGILENT_NO_PROFILE, CYCLES,
    SHIMADZU_PROFILE, TRUNCATED,
};

/// The run parameter that holds the record (`conv::resoconto`).
pub(crate) const PARAM: &str = "mzLab conversion/1";

/// Cause of an mzML whose record says the run was not read in full, for a loss the record gives no count of.
pub const RECORDED: &str = "warn.file.recordedPartial";

/// What the stderr line of a read adds after its counts for `cause`, empty for most.
pub(super) fn end_words(cause: &str) -> &'static str {
    match cause {
        TRUNCATED => ", the file ends before the rest",
        AGILENT_NO_PEAKS => ", AcqData/MSPeak.bin is missing or empty",
        AGILENT_NO_PROFILE => ", AcqData/MSProfile.bin is missing or empty",
        SHIMADZU_PROFILE => ", the others are profile scans, not read yet",
        RECORDED => ", the run it was converted from was not read in full",
        _ => "",
    }
}

impl Losses {
    /// A cause that stands with every item read: wrong m/z, or a loss recorded with no count.
    pub(super) fn told_when_whole(cause: &str) -> bool {
        cause == Self::WATERS_NO_CALIBRATION || cause == RECORDED
    }
    /// The read of an mzML whose record is `record` (the JSON text): when the file itself lacks nothing and the record says the run did, the counts and
    /// the cause of the record. A loss found in the file comes first.
    pub(crate) fn with_record(self, record: Option<&str>) -> Losses {
        if self.partial() {
            return self;
        }
        let Some(r) = record.and_then(|t| crate::json::parse(t.as_bytes()).ok()) else {
            return self;
        };
        if r.get("partial").and_then(|v| v.bool()) != Some(true) {
            return self;
        }
        let count = |k| r.get(k).and_then(|v| v.f64()).map_or(0, |n| n as usize);
        let (declared, read) = (count("declared"), count("read"));
        let cause = r
            .get("loss")
            .and_then(|v| v.str())
            .and_then(cause_key)
            .unwrap_or(RECORDED);
        let of = |cause| Losses {
            declared: declared.max(read),
            read,
            cause,
            ..self
        };
        let l = if other_mz_words(cause).is_some() {
            // every spectrum is concerned, as the reader of the run says it
            Losses {
                headers: read,
                ..of(cause)
            }
        } else if read < declared {
            of(cause)
        } else {
            of(RECORDED)
        };
        match r.get("unit").and_then(|v| v.str()) {
            Some(CYCLES) => l.in_cycles(),
            _ => l,
        }
    }
}

/// The record in `run_text`, the text of an mzML from `<run ` to its first spectrum.
pub(crate) fn record_in(run_text: &str) -> Option<String> {
    let (_, rest) = run_text.split_once(&format!("name=\"{PARAM}\" value=\""))?;
    rest.split_once('"')
        .map(|(v, _)| crate::method::xml_unescape(v))
}

#[cfg(test)]
#[path = "recorded_tests.rs"]
mod tests;
