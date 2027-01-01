#![cfg(feature = "waters")]
//! The drift times of a Waters ion-mobility function (`_funcNNN.ind` and `.cdt`): each point of the mzML has the one of its bin, and the spectrum stays the one
//! of the DAT. A part that is missing or damaged is named, and its scans are read summed over the bins. Synthetic folder, invented numbers.
mod common_shell;
mod common_waters;
use common_waters::*;
use mzlab_core::mzml::{self, Item, Mobility, Spectrum};
use mzlab_core::readers::{Limits, Reader};

type Files = Vec<(String, Vec<u8>)>;

fn open(f: Files) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap_or_else(|e| panic!("{}", e.key))
}

fn written(l: &mut dyn Reader) -> (String, Vec<(Spectrum, Option<Mobility>)>) {
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut out, &mut |_, _| {}).unwrap();
    let (mut spectra, mut mob) = (Vec::new(), None);
    mzml::parse(&out[..], |it| match it {
        Item::Mobility(m) => mob = Some(m),
        Item::Spectrum(s) => spectra.push((s, mob.take())),
        _ => {}
    })
    .unwrap();
    (String::from_utf8(out).unwrap(), spectra)
}

/// The notices about the mobility, without the name of the folder.
fn notices(l: &mut dyn Reader) -> Vec<String> {
    let doc: serde_json::Value = serde_json::from_str(&l.method(0).unwrap()).unwrap();
    let all = doc["warnings"].as_array().cloned().unwrap_or_default();
    let place = |w: &serde_json::Value| Some(w["place"].as_str()?.split_once(": ")?.1.to_string());
    let all = all.iter().filter_map(place);
    all.filter(|p| p.contains("mobility") || p.contains("drift"))
        .collect()
}

/// How many scans of `f` have drift times, after a check that every spectrum is the one of the folder without them.
fn with_drift(l: &mut dyn Reader) -> usize {
    let mut summed = open(folder_file());
    let (text, spectra) = written(l);
    assert_eq!(spectra.len(), 3);
    for (k, (s, m)) in spectra.iter().enumerate() {
        let want = summed.scan(0, k).unwrap();
        let shown = l.scan(0, k).unwrap();
        for s in [s, &shown] {
            assert_eq!((&s.mz, &s.intensity), (&want.mz, &want.intensity), "{k}");
            assert_eq!(s.rt, want.rt, "{k}");
        }
        assert_eq!(shown.profile, want.profile, "{k}");
        assert!(m.is_none() || m.as_ref().unwrap().unit == "ms");
    }
    let n = spectra.iter().filter(|s| s.1.is_some()).count();
    // the arrays of the vocabulary, and a word on each scan of the function that has none
    assert_eq!(text.matches("\"MS:1003007\"").count(), n);
    let told = text.matches("name=\"drift times\"").count();
    assert!(told == 0 || told == 3 - n, "{told}");
    n
}

#[test]
fn every_point_has_the_drift_time_of_its_bin() {
    for (packed, twins) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut l = open(drift_folder(packed, twins));
        assert_eq!(with_drift(&mut *l), 3, "{packed} {twins}");
        assert!(notices(&mut *l).is_empty());
        for (k, (_, m)) in written(&mut *l).1.into_iter().enumerate() {
            let m = m.unwrap();
            let (x, y) = m.apart.unwrap();
            let drift = m.values.unwrap();
            let got: Vec<_> = (0..x.len()).map(|i| (x[i], drift[i], y[i])).collect();
            let mz = l.scan(0, k).unwrap().mz;
            let want = drift_points(k as u32).into_iter();
            let want = want.map(|(j, b, y)| (mz[j], f64::from(b) * 0.0625, f64::from(y)));
            assert_eq!(got, want.collect::<Vec<_>>(), "{packed} {twins} {k}");
        }
        let head = l.scan_header(0, 0).unwrap();
        let bins = head.iter().find(|f| f.name == "ion mobility").unwrap();
        assert_eq!(bins.valore, "60 bins of 0.0625 ms");
        assert_eq!(common_shell::mobility_units(&mut *l), [Some("ms"); 2]);
    }
}

/// The method says how many pushes a bin adds; another function has the frequency when this one does not.
#[test]
fn a_bin_can_add_more_pushes_and_the_frequency_can_be_the_one_of_another_function() {
    let mut f = drift_folder(true, false);
    let part = |f: &mut Files, n: &str| f.iter().position(|x| x.0 == n).unwrap();
    let i = part(&mut f, "_extern.inf");
    f[i].1.extend(b"ADC Pushes Per IMS Increment\t\t\t2\r\n");
    let i = part(&mut f, "_FUNC001.STS");
    f[i].1 = sts_pusher(3, 0, true);
    let mut none = open(f.clone());
    assert_eq!(with_drift(&mut *none), 0);
    let why = "function 1: drift times, no pusher frequency in the .STS tables";
    assert_eq!(notices(&mut *none), [why]);
    f.push(("_FUNC002.STS".into(), sts_pusher(3, PUSHER_HZ, true)));
    let mut l = open(f);
    assert_eq!(with_drift(&mut *l), 3);
    let first = written(&mut *l).1.remove(0).1.unwrap();
    assert_eq!(first.values.unwrap()[0], 10.0 * 0.125);
}

#[test]
fn a_missing_or_unknown_file_leaves_the_summed_spectra_and_is_named() {
    type Change = fn(&mut Files);
    let without: [(Change, &str); 5] = [
        (
            |f| f.retain(|x| !x.0.ends_with(".cdt")),
            "function 1: drift times, _func001.cdt missing",
        ),
        (
            |f| f.retain(|x| !x.0.ends_with(".ind")),
            "function 1: drift times, _func001.ind missing",
        ),
        (|f| f.retain(|x| !x.0.starts_with("_func")), "ion mobility"),
        (
            |f| f[6].1[0] = 7,
            "function 1: drift times, unknown layout of _func001.ind",
        ),
        (
            |f| f[6].1.truncate(20),
            "function 1: drift times, unknown layout of _func001.ind",
        ),
    ];
    for (change, why) in without {
        for packed in [false, true] {
            let mut f = drift_folder(packed, false);
            assert_eq!(f[6].0, "_func001.ind");
            change(&mut f);
            let mut l = open(f);
            assert_eq!(with_drift(&mut *l), 0, "{why}");
            assert_eq!(notices(&mut *l), [why]);
            assert_eq!(l.losses(0).unwrap().lost(), 0, "every spectrum is read");
        }
    }
}

#[test]
fn a_file_cut_short_keeps_the_drift_times_of_its_whole_frames() {
    for packed in [false, true] {
        for name in ["_func001.ind", "_func001.cdt"] {
            let mut f = drift_folder(packed, false);
            let b = &mut f.iter_mut().find(|x| x.0 == name).unwrap().1;
            b.truncate(b.len() - 12);
            let mut l = open(f);
            assert_eq!(with_drift(&mut *l), 2, "{packed} {name}");
            assert_eq!(
                notices(&mut *l),
                ["function 1: drift times of 1 of 3 scans"]
            );
        }
    }
}

/// A frame whose points are not the ones of the DAT is not used, and a function without a frame that fits is named.
#[test]
fn a_damaged_frame_is_summed() {
    for packed in [false, true] {
        let f = drift_folder(packed, false);
        let size = f[7].1.len() / 3;
        let mut one = f.clone();
        one[7].1[size + 4..size + 60].fill(0xFF);
        let mut l = open(one);
        assert_eq!(with_drift(&mut *l), 2, "{packed}");
        let mut all = f;
        for k in 0..3 {
            let at = k * size;
            all[7].1[at + 4..at + 60].fill(0xFF);
        }
        let mut l = open(all);
        assert_eq!(with_drift(&mut *l), 0, "{packed}");
        let why = "function 1: drift times, other points than _FUNC001.DAT";
        assert_eq!(notices(&mut *l), [why]);
    }
}

/// SONAR writes the same files with the positions of its quadrupole as bins: they are no drift times.
#[test]
fn the_bins_of_a_sonar_function_are_no_drift_times() {
    let mut f = drift_folder(true, false);
    let i = f.iter().position(|x| x.0 == "_extern.inf").unwrap();
    f[i].1.extend(b"UseSONARMode\t\t\t\tTRUE\r\n");
    assert_eq!(with_drift(&mut *open(f)), 0);
}

/// The summed spectrum of a SONAR function says which range its quadrupole crossed.
#[test]
fn a_sonar_scan_states_the_range_of_its_quadrupole() {
    let mut f = drift_folder(true, false);
    let i = f.iter().position(|x| x.0 == "_extern.inf").unwrap();
    f[i].1
        .extend(b"UseSONARMode\t\t\t\tTRUE\r\nSONARQuadrupoleStartMass\t\t100.0\r\n");
    f[i].1
        .extend(b"SONARQuadrupoleStopMass\t\t900.0\r\nSONARQuadrupolePeakWidth\t\t15\r\n");
    let header = open(f).scan_header(0, 0).unwrap();
    let range = header
        .iter()
        .find(|x| x.name == "quadrupole range")
        .unwrap();
    assert_eq!(range.valore, "100-900, peak width 15");
}

/// `drift_folder` with a function 3 of one peak at each of the 60 times `time(k)`, with no title in `_extern.inf`.
fn with_third(time: impl Fn(usize) -> f32) -> Files {
    let mut f = drift_folder(false, false);
    let functions = f.iter_mut().find(|x| x.0 == "_FUNCTNS.INF").unwrap();
    let record = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
    functions.1.extend(record);
    let (mut dat, mut idx) = (Vec::new(), Vec::new());
    for k in 0..60 {
        idx.extend(idx_row(dat.len() as u32, 1, 500.0, time(k)));
        dat.extend(word_int(500).to_le_bytes());
        dat.extend(word_mz(250.0).to_le_bytes());
    }
    f.push(("_FUNC003.DAT".into(), dat));
    f.push(("_FUNC003.IDX".into(), idx));
    f
}

#[test]
fn a_function_turned_over_the_drift_times_is_left_out_with_a_note() {
    // 60 scans at the drift times of the 60 bins of 0.0625 ms of function 1
    let mut l = open(with_third(|k| k as f32 * 0.0625));
    assert_eq!(l.index(0).unwrap().len(), 3);
    assert!(notices(&mut *l)
        .iter()
        .any(|n| n.starts_with("function 3: a copy")));
    // as many scans at times of their own are a function like any other
    let mut l = open(with_third(|k| 0.02 + k as f32 * 0.03));
    assert_eq!(l.index(0).unwrap().len(), 63);
}

/// An MSConvert-like mzML with one spectrum per drift bin: `frames` as `(function, time, bins)`, the bins 0.0625 ms wide.
fn binned(frames: &[(u8, String, usize)]) -> Files {
    let cv = |a: &str, v: &str| format!("<cvParam cvRef=\"MS\" accession=\"{a}\" value=\"{v}\"/>");
    let (mut spectra, mut k) = (String::new(), 0);
    let mut seen = [0usize; 8];
    for (function, time, bins) in frames {
        for bin in 0..*bins {
            seen[usize::from(*function)] += 1;
            spectra += &format!(
                "<spectrum index=\"{k}\" id=\"function={function} process=0 scan={}\" defaultArrayLength=\"0\">{}{}<scanList count=\"1\"><scan>{}{}</scan></scanList><binaryDataArrayList count=\"0\"/></spectrum>\n",
                seen[usize::from(*function)],
                cv("MS:1000511", "1"),
                cv("MS:1000130", ""),
                cv("MS:1000016", time),
                cv("MS:1002476", &(bin as f64 * 0.062_499_2).to_string()),
            );
            k += 1;
        }
    }
    let text = format!(
        "<?xml version=\"1.0\"?><mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><run id=\"r\"><spectrumList count=\"{k}\">\n{spectra}</spectrumList></run></mzML>"
    );
    vec![("run.mzML".into(), text.into_bytes())]
}

#[test]
fn two_waters_functions_of_an_mzml_are_never_one_scan_and_a_turned_copy_is_left_out() {
    // function 1 the sample, function 2 another one at the same times, function 3 function 1 turned over (times rounded, as written)
    let mut frames = Vec::new();
    for time in ["0.5", "1.0", "1.5"] {
        frames.push((1, time.to_string(), 60));
        frames.push((2, time.to_string(), 60));
    }
    frames.extend((0..60).map(|j| (3, format!("{:.4}", j as f64 * 0.0625), 2)));
    let mut l = open(binned(&frames));
    assert_eq!(l.index(0).unwrap().len(), 6);
    assert!(notices(&mut *l)
        .iter()
        .any(|n| n.starts_with("function 3: a copy")));
}
