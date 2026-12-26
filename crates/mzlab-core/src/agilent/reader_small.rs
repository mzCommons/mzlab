//! The small files of an Agilent folder, read whole before its scans.

use super::*;

/// The small files of the folder, and the names of the ones that could not be read.
pub(super) type Small = (Vec<(&'static str, Vec<u8>)>, Vec<String>);

/// The folder has the list of its scans (`MSScan.bin`, or a ChemStation file).
pub(super) fn has_index(fs: &FileSet) -> bool {
    let mut any = [SCAN, DATA_MS].iter().chain(&MSD);
    any.any(|n| find(fs, n).is_some())
}

/// The folder has the traces of a MassHunter module (`.cd` with its `.cg`).
pub(super) fn has_traces(fs: &FileSet) -> bool {
    [".cd", ".cg"].iter().all(|e| fs.find(e).is_some())
}

/// A run without the list of its scans is what its detectors measured. `points`: it has the points of scans, which cannot be found without that list.
pub(super) fn detectors_only(mut d: AgilentD, points: bool) -> Result<AgilentD> {
    if d.traces.is_empty() {
        // a file of a detector that does not read is damaged; without one, it is the scans that are missing
        return Err(match d.notes.first().filter(|_| d.detectors_lost > 0) {
            Some(note) => Error::new("err.file.agilent").with("detail", note),
            None => Error::new("err.file.agilentNoScan").with("name", &d.name),
        });
    }
    if points {
        d.damaged = 1;
        d.notes.push(format!("{SCAN} is missing: the spectra of {} are not read", d.data_file));
    }
    Ok(d)
}

/// The members of `OTHERS` among them.
pub(super) fn others<'a>(small: &'a [(&'static str, Vec<u8>)]) -> Vec<(&'a str, &'a [u8])> {
    small
        .iter()
        .filter(|(k, _)| OTHERS.contains(k))
        .map(|(k, b)| (*k, b.as_slice()))
        .collect()
}

/// `scans`: whether the index of the scans is among them; the one of an ion-mobility run is not (`take_ims`).
pub(super) fn read_small(
    fs: &mut FileSet,
    left: &mut u64,
    limits: &Limits,
    scans: bool,
) -> Result<Small> {
    let (mut small, mut unread) = (Vec::new(), Vec::new());
    for n in RUN.into_iter().chain(OTHERS) {
        // the index, its layout and data.ms are the run; any other member that cannot be read is left out and named
        if let (Some(i), true) = (find(fs, n), [SCAN, XSD, DATA_MS, MSD[0]].contains(&n)) {
            small.push((n, lc::read_all(fs, i, left, limits)?));
        } else if let Some(b) = lc::side(fs, n, left, &mut unread, limits)? {
            small.push((n, b));
        }
    }
    let has = |n: &str| small.iter().any(|(k, _)| *k == n);
    let empty = small.iter().any(|(k, b)| *k == SCAN && b.is_empty());
    if scans && empty && !has(DATA_MS) && !MSD.iter().any(|n| has(n)) {
        return Err(
            Error::new("err.file.agilent").with("detail", "AcqData/MSScan.bin is empty (0 bytes)")
        );
    }
    Ok((small, unread))
}
