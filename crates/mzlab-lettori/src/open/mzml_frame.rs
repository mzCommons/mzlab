//! The points of a spectrum with an ion mobility array, for the mzML that is written and for the mobility map (`SpectrumExtra::frame`): the parser adds
//! the points of equal m/z, as the readers of the makers' files do, and keeps the points of the file beside them.
use mzlab_core::mzml::{Extra, Mobility, Spectrum};
use mzlab_core::mzmlwrite::{Column, Frame, MOBILITY_ARRAYS};

/// The frame of `s`, whose bytes are `xml`, from its mobility `m`; `None` when `m` has no value for each point. A file that orders its points by
/// mobility gives one m/z in several places: `s` and its `extras` come out ascending with each m/z once.
pub(super) fn take(
    s: &mut Spectrum,
    extras: &mut [Extra],
    m: Mobility,
    xml: &[u8],
) -> Option<Frame> {
    let mob = m.values?;
    let (mz, y) = m.apart.unwrap_or_else(|| {
        let y = (0..s.mz.len()).map(|i| s.intensity_f64(i)).collect();
        (s.mz.clone(), y)
    });
    if mz.is_empty() || mz.len() != mob.len() || mz.len() != y.len() {
        return None;
    }
    let order = crate::order::ascending(mz.len(), &|i| mz[i]);
    let sorted = |v: &[f64]| -> Vec<f64> {
        let at = |k: usize| order.as_ref().map_or(k, |o| o[k]);
        (0..v.len()).map(|k| v[at(k)]).collect()
    };
    let (points, y) = (sorted(&mz), sorted(&y));
    if order.is_some() {
        // sums the values of the points of equal m/z, already in order
        let added = |v: &[f64]| -> Vec<f64> {
            let mut out: Vec<f64> = Vec::new();
            for (k, x) in v.iter().enumerate() {
                match out.last_mut() {
                    Some(sum) if points[k] == points[k - 1] => *sum += x,
                    _ => out.push(*x),
                }
            }
            out
        };
        for e in extras.iter_mut().filter(|e| e.values.len() == mz.len()) {
            e.values = added(&sorted(&e.values));
        }
        let sums = added(&y);
        s.intensity = sums.iter().map(|v| *v as f32).collect();
        s.wide = s.wide.take().map(|_| sums);
        s.mz = points.clone();
        s.mz.dedup();
    }
    Some(Frame {
        intensity: Column::of(y),
        mobility: Column::of(sorted(&mob)),
        array: array_of(xml),
        mz: points,
    })
}

/// Which mobility array the spectrum `xml` has (its place in `MOBILITY_ARRAYS`).
fn array_of(xml: &[u8]) -> u8 {
    let text = String::from_utf8_lossy(xml);
    let list = text.find("<binaryDataArrayList").map_or("", |a| &text[a..]);
    let named = |t: &(&str, &str)| list.contains(&format!("accession=\"{}\"", t.0));
    MOBILITY_ARRAYS.iter().position(named).unwrap_or(0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_in_the_order_of_the_ramp_give_a_frame_by_mz() {
        let mut s = Spectrum {
            mz: vec![100.0, 200.0, 100.0, 150.0],
            intensity: vec![1.0, 2.0, 4.0, 8.0],
            ..Spectrum::default()
        };
        let mut extras = [Extra {
            values: vec![5.0, 6.0, 7.0, 8.0],
            ..Extra::default()
        }];
        let m = Mobility {
            values: Some(vec![0.75, 0.75, 1.5, 1.5]),
            ..Mobility::default()
        };
        let xml = b"<spectrum><binaryDataArrayList><cvParam accession=\"MS:1002477\"/>";
        let f = take(&mut s, &mut extras, m, xml).unwrap();
        assert_eq!(f.mz, [100.0, 100.0, 150.0, 200.0]);
        assert_eq!(f.intensity, vec![1.0, 4.0, 8.0, 2.0].into());
        assert_eq!(f.mobility, vec![0.75, 1.5, 1.5, 0.75].into());
        assert_eq!((f.term().0, f.unit()), ("MS:1002477", "ms"));
        assert_eq!(s.mz, [100.0, 150.0, 200.0]);
        assert_eq!(s.intensity, [5.0, 8.0, 2.0]);
        assert_eq!(extras[0].values, [5.0, 8.0, 6.0]);
    }

    #[test]
    fn a_scan_with_one_mobility_has_no_frame() {
        let m = Mobility {
            scan: Some((1.25, "k0")),
            ..Mobility::default()
        };
        assert_eq!(take(&mut Spectrum::default(), &mut [], m, b""), None);
    }
}
