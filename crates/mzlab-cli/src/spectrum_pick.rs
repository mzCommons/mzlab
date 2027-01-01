//! The scan a number names. A number can belong to several scans: one per function of a Waters file, one per frame of an ion mobility file; and the scans of
//! one frame share their time, so the time alone does not pick a scan either.

use mzlab_core::error::{Error, Result};

use crate::extract::Sample;

/// The row of the scan numbered `no`. With a level asked for (`given`): the first of it, else the first of all, a scan of the sample before one of a lock mass.
/// With none: a scan of the sample before one of a lock mass whatever its level, `level` first among them. The choice among several is logged on stderr.
pub(super) fn by_number(s: &mut Sample, no: i64, level: u8, given: bool) -> Result<usize> {
    let scans = &s.routes.idx.scans;
    let same: Vec<usize> = (0..scans.len())
        .filter(|&i| scans[i].number(i) == no)
        .collect();
    let i = (same.iter().copied())
        .min_by_key(|&i| {
            let (other, lock) = (scans[i].level != level, scans[i].is_lock());
            if given {
                (other, lock)
            } else {
                (lock, other)
            }
        })
        .ok_or_else(|| Error::new("err.scan.unknown").with("id", no))?;
    if same.len() > 1 {
        let level = scans[i].level;
        s.note += &format!(
            "note: {}\n",
            crate::error_text::warning(&crate::convert::Notice {
                key: "warn.scan.repeated",
                params: vec![
                    ("n", same.len().to_string()),
                    ("name", s.name.clone()),
                    ("no", no.to_string()),
                    ("row", i.to_string()),
                    ("level", level.to_string()),
                ],
            })
        );
    }
    Ok(i)
}

/// Another scan of the same level has the time of scan `i`.
pub(super) fn shares_time(s: &Sample, i: usize) -> bool {
    let scans = &s.routes.idx.scans;
    let me = &scans[i];
    (scans.iter().enumerate()).any(|(j, x)| j != i && x.level == me.level && x.rt == me.rt)
}
