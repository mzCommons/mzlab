//! The points of a scan with their ion mobility, from a readers module to the `mobility` module of the site: two `.wasm` with a memory each, so a scan
//! crosses as one block of bytes (`pack`) that `Frames` reads back. The map then reads the maker's file and no mzML is written for it.

use crate::error::{Error, Result};
use crate::idxread::Scan;
use crate::mzmlwrite::{Column, Frame};
use crate::readers::{Field, Reader};
use crate::source::{with_row, Scansioni, SpectrumPoints};
use crate::transport::{decode_frame, encode_frame};

/// The first byte of a packed scan whose points have a mobility of their own, else 0.
const OWN: u8 = 1;

/// Scan `k` of sample `c` in the form its extras have in the transport (`encode_frame`: no code of its own in a readers module); the mobilities of
/// a scan without a frame are zeros that nothing reads.
pub fn pack(l: &mut dyn Reader, c: usize, k: usize) -> Result<Vec<u8>> {
    let s = crate::mzidx_reader::spettro(&mut *l, c, k)?;
    let frame = l.scan_extra(c, k, &s).frame.filter(|f| !f.mz.is_empty());
    let own = if frame.is_some() { OWN } else { 0 };
    let f = frame.unwrap_or_else(|| Frame {
        mobility: Column::F32(vec![0.0; s.mz.len()]),
        intensity: s.wide.map_or(Column::F32(s.intensity), Column::F64),
        mz: s.mz,
        array: 0,
    });
    Ok(encode_frame(own, &f))
}

fn unpack(b: &[u8]) -> Result<SpectrumPoints> {
    let (first, f) = decode_frame(b)?;
    let (mob, unit) = if first == OWN {
        let unit = f.unit();
        (f.mobility.wide(), unit)
    } else {
        (Vec::new(), "")
    };
    Ok(SpectrumPoints {
        mz: f.mz,
        y: f.intensity.wide(),
        mob,
        unit,
    })
}

/// The scans of a sample through `get`, which gives scan `k` packed; for the routes of the mobility only.
pub struct Frames<F>(pub F);

fn unread<T>() -> Result<T> {
    Err(Error::new("err.route.unavailable"))
}

impl<F: FnMut(usize) -> Result<Vec<u8>>> Scansioni for Frames<F> {
    fn mobility_points(&mut self, sc: &Scan) -> Result<Option<SpectrumPoints>> {
        let k = sc.k.ok_or_else(|| Error::new("err.scan.outside"))?;
        Ok(with_row(unpack(&(self.0)(k)?)?, sc))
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
        let points = |first: u8, f: Frame| {
            let mut frames = Frames(|k| {
                assert_eq!(k, 7);
                Ok(encode_frame(first, &f))
            });
            frames
                .mobility_points(&row)
                .expect("the scan is read")
                .expect("it has a mobility")
        };
        let frame = || Frame {
            mz: vec![100.5, 200.5],
            intensity: vec![7.0, 8.0].into(),
            mobility: Column::F64(vec![12.1, 13.1]),
            array: 1,
        };
        // each point with its own
        let own = points(OWN, frame());
        assert_eq!((own.mz, own.y), (vec![100.5, 200.5], vec![7.0, 8.0]));
        assert_eq!((own.mob, own.unit), (vec![12.1, 13.1], frame().unit()));
        // the scan has one
        let one = points(0, frame());
        assert_eq!((one.mz, one.y), (vec![100.5, 200.5], vec![7.0, 8.0]));
        assert_eq!((one.mob, one.unit), (vec![0.75], "k0"));
        // a block cut short is an error
        let cut = encode_frame(OWN, &frame());
        let mut short = Frames(|_| Ok(cut[..20].to_vec()));
        assert!(short.mobility_points(&row).is_err());
        // a row without a scan of the file
        let mut none = Frames(|_| Ok(Vec::new()));
        assert!(none.mobility_points(&Scan::default()).is_err());
    }
}
