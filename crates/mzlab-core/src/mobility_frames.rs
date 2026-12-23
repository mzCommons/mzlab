//! The points of a scan with their ion mobility, from a readers module to the `mobility` module of the site: two `.wasm` with a memory each, so a scan
//! crosses as one list of numbers (`pack`) that `Frames` reads back. The map then reads the maker's file and no mzML is written for it.

use crate::error::{Error, Result};
use crate::idxread::Scan;
use crate::readers::{Field, Reader};
use crate::source::{frame_points, with_row, Scansioni, SpectrumPoints};

/// The units by their number in a packed scan; 0 is a scan whose points have no mobility of their own.
const UNITS: [&str; 4] = ["", "k0", "ms", ""];

/// Scan `k` of sample `c`: the number of its unit, the m/z, the intensities, then the mobilities when each point has one.
pub fn pack(l: &mut dyn Reader, c: usize, k: usize) -> Result<Vec<f64>> {
    let p = frame_points(l, c, k)?;
    let unit = match (p.mob.is_empty(), p.unit) {
        (true, _) => 0.0,
        (_, "k0") => 1.0,
        (_, "ms") => 2.0,
        _ => 3.0,
    };
    let mut o = Vec::with_capacity(1 + p.mz.len() * 3);
    o.push(unit);
    o.extend(p.mz);
    o.extend(p.y);
    o.extend(p.mob);
    Ok(o)
}

fn unpack(mut v: Vec<f64>) -> Option<SpectrumPoints> {
    let code = *v.first()? as usize;
    let n = (v.len() - 1) / if code == 0 { 2 } else { 3 };
    let mob = v.split_off(1 + 2 * n);
    let y = v.split_off(1 + n);
    v.remove(0);
    Some(SpectrumPoints {
        mz: v,
        y,
        mob,
        unit: UNITS.get(code)?,
    })
}

/// The scans of a sample through `get`, which gives scan `k` packed; for the routes of the mobility only.
pub struct Frames<F>(pub F);

fn unread<T>() -> Result<T> {
    Err(Error::new("err.route.unavailable"))
}

impl<F: FnMut(usize) -> Result<Vec<f64>>> Scansioni for Frames<F> {
    fn mobility_points(&mut self, sc: &Scan) -> Result<Option<SpectrumPoints>> {
        let k = sc.k.ok_or_else(|| Error::new("err.scan.outside"))?;
        Ok(unpack((self.0)(k)?).and_then(|p| with_row(p, sc)))
    }

    fn spettro(&mut self, _sc: &Scan) -> Result<(Vec<f64>, Vec<f64>)> {
        unread()
    }

    fn scan_header(&mut self, _sc: &Scan) -> Result<Vec<Field>> {
        unread()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packed_scan_is_read_back_with_its_unit_or_the_mobility_of_its_row() {
        let row = Scan {
            k: Some(7),
            mob: 0.75,
            mob_unit: 1,
            ..Scan::default()
        };
        let points = |v: Vec<f64>| {
            let mut f = Frames(|k| {
                assert_eq!(k, 7);
                Ok(v.clone())
            });
            f.mobility_points(&row)
                .expect("the scan is read")
                .expect("it has a mobility")
        };
        // each point with its own
        let own = points(vec![2.0, 100.5, 200.5, 7.0, 8.0, 12.0, 13.0]);
        assert_eq!((own.mz, own.y), (vec![100.5, 200.5], vec![7.0, 8.0]));
        assert_eq!((own.mob, own.unit), (vec![12.0, 13.0], "ms"));
        // the scan has one
        let one = points(vec![0.0, 100.5, 200.5, 7.0, 8.0]);
        assert_eq!((one.mz, one.y), (vec![100.5, 200.5], vec![7.0, 8.0]));
        assert_eq!((one.mob, one.unit), (vec![0.75], "k0"));
        // a row without a scan of the file
        let mut none = Frames(|_| Ok(Vec::new()));
        assert!(none.mobility_points(&Scan::default()).is_err());
    }
}
