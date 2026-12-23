//! A run whose scans keep one point per bin of a time-of-flight detector under a centroid label (a timsTOF frame summed over its mobility): the points of
//! a peak are joined before the detection, so an ion is one row with its whole area, not one per bin. Invented ions and numbers.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::lrscreen::{adjusted, bin_of, centroid_wanted, Switch};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series::analyse_file;
use mzlab_feat::table::FileFeatures;

const SCANS: usize = 60;
/// The top bins of the ions that elute; the background is at other bins, the same in every scan.
const IONS: [usize; 3] = [180_300, 233_900, 281_700];

/// Point `i` of the five of a peak in scan `t`: a Gaussian about two bins wide, with its centre up to 0.25 bins from the middle.
fn shape(i: usize, t: usize) -> f64 {
    let x = i as f64 - 2.0 - 0.25 * ((t * 7 % 5) as f64 - 2.0) / 2.0;
    (-x * x / (2.0 * 0.8 * 0.8)).exp()
}

fn mz_of(j: usize) -> f64 {
    let r = j as f64 * 0.8e-4;
    r * r
}

/// `bins`: the points of each peak; else the peak list of the same run.
fn index(bins: bool) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(SCANS).unwrap();
    for t in 0..SCANS {
        let rt = 0.02 * t as f64;
        let level = (-(rt - 0.6) * (rt - 0.6) / (2.0 * 0.08 * 0.08)).exp();
        let mut tops: Vec<(usize, f64)> = IONS.iter().map(|&j| (j, 4.0e5 * level)).collect();
        tops.extend((0..60).map(|k| (170_000 + 2111 * k, 900.0 + 100.0 * ((k + t) % 4) as f64)));
        tops.sort_by_key(|x| x.0);
        let mut points: Vec<(f64, f64)> = Vec::new();
        for (j, h) in tops {
            let peak = (0..5).map(|i| (mz_of(j + i - 2), h * shape(i, t)));
            if bins {
                points.extend(peak);
            } else {
                let (sum, all) = peak.fold((0.0, 0.0), |a, p| (a.0 + p.1, a.1 + p.0 * p.1));
                points.push((all / sum, sum));
            }
        }
        let s = Spectrum {
            index: t,
            id: format!("scan={}", t + 1),
            level: 1,
            rt,
            polarity: 1,
            filter: "TOFMS + ms".into(),
            mz: points.iter().map(|p| p.0).collect(),
            intensity: points.iter().map(|p| p.1 as f32).collect(),
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let p = prepare(&mut mzml.clone(), mzml.len() as u64, "tof.mzML").unwrap();
    let b = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let n = b.len() as u64;
    Index::open(b, n).unwrap()
}

fn table(bins: bool, centroid: Switch) -> (FileFeatures, Recipe) {
    let mut ix = index(bins);
    let mut r = Recipe::for_index(&mut ix).unwrap();
    r.screen.centroid = centroid;
    let r = adjusted(&mut ix, r).unwrap();
    (analyse_file(&mut ix, &r).unwrap(), r)
}

/// The rows of an ion: any of its points.
fn rows(f: &FileFeatures, j: usize) -> Vec<usize> {
    let near = |i: &usize| f.mz[*i] > mz_of(j - 4) && f.mz[*i] < mz_of(j + 4);
    (0..f.len()).filter(near).collect()
}

#[test]
fn an_ion_is_one_row_with_the_area_of_all_its_points() {
    let mut ix = index(true);
    let r = Recipe::for_index(&mut ix).unwrap();
    assert!(centroid_wanted(&mut ix, &r) && bin_of(&mut ix).is_some());

    let ((auto, ra), (off, ro)) = (table(true, Switch::Auto), table(true, Switch::Off));
    assert!(ra.screen.centroided && !ro.screen.centroided);
    for j in IONS {
        let (one, many) = (rows(&auto, j), rows(&off, j));
        assert_eq!(one.len(), 1, "{:?}", auto.mz);
        assert!((auto.mz[one[0]] / mz_of(j) - 1.0).abs() < 1e-6);
        // the defect: the points detected one by one
        assert!(many.len() > 1, "{:?}", off.mz);
        assert!(many.iter().all(|&i| off.area[i] < 0.8 * auto.area[one[0]]));
    }
}

/// The run with its points joined gives the table of the same run as a peak list, which is left as it is.
#[test]
fn the_table_is_the_one_of_the_peak_list_of_the_run() {
    let ((bins, _), (list, r)) = (table(true, Switch::Auto), table(false, Switch::Auto));
    assert!(!r.screen.centroided);
    assert_eq!((bins.len(), list.len()), (IONS.len(), IONS.len()));
    for i in 0..list.len() {
        assert!((bins.mz[i] / list.mz[i] - 1.0).abs() < 1e-6);
        assert!((bins.area[i] / list.area[i] - 1.0).abs() < 1e-4);
        assert_eq!(bins.rt[i], list.rt[i]);
    }
}
