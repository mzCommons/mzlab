//! Tests of `features_note`: the recipe line, the profile warning and the `features-notes/1` file for unit-resolution files, the threshold on both sides
//! of one half of the MS1 scans, and the same notices as the `estimates/1` of the Flow.

use super::*;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};
use mzlab_ops::run::feat::lr_note;
use mzlab_ops::run::feat::run_estimate::estimate_of;

/// A unit-resolution mzML of `n` MS1 scans: one ion at 152.2 eluting at the middle; the first `profiles` scans are profile points (0.1 Da grid, FWHM
/// 0.7 Da), the others one centroid each.
fn mzml(profiles: usize, n: usize) -> Vec<u8> {
    let head = Header {
        run: "q1".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::with_options(Vec::new(), &head, Options::default()).unwrap();
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.02 * i as f64;
        let h = 2e5 * (-0.5 * ((i as f64 - n as f64 / 2.0) / 4.0).powi(2)).exp();
        let profile = i < profiles;
        let (mz, y): (Vec<f64>, Vec<f32>) = if profile {
            let mz: Vec<f64> = (0..300).map(|k| 120.0 + 0.1 * k as f64).collect();
            let y = mz
                .iter()
                .map(|&m| (h * (-0.5 * ((m - 152.2) / 0.3).powi(2)).exp() + 20.0) as f32)
                .collect();
            (mz, y)
        } else {
            (vec![152.2], vec![(h + 20.0) as f32])
        };
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile,
            filter: "+ p ESI Q1MS [120.000-150.000]".into(),
            precursor: None,
            mz,
            intensity: y,
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// A unit-resolution mzML of `n` scans all LABELLED profile whose points are isolated ion counts (nominal and half-integer masses, never a run): a
/// centroid file under a wrong label. The ion at 152.2 elutes at the middle.
fn mzml_mislabelled(n: usize) -> Vec<u8> {
    let head = Header {
        run: "q1".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::with_options(Vec::new(), &head, Options::default()).unwrap();
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let h = 2e5 * (-0.5 * ((i as f64 - n as f64 / 2.0) / 4.0).powi(2)).exp();
        let mut mz: Vec<f64> = (0..12)
            .map(|k| 101.3 + 9.7 * k as f64 + 0.011 * i as f64)
            .collect();
        mz.push(152.2);
        mz.sort_by(|a, b| a.total_cmp(b));
        let y = mz
            .iter()
            .map(|&m| {
                if (m - 152.2).abs() < 1e-9 {
                    (h + 20.0) as f32
                } else {
                    20.0
                }
            })
            .collect();
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.5 + 0.02 * i as f64,
            polarity: 1,
            profile: true,
            filter: "+ p ESI Q1MS [100.000-250.000]".into(),
            precursor: None,
            mz,
            intensity: y,
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// The file with `profiles` profile scans among 40, its index kept in a folder of its own, and what `features` makes of it in that folder.
struct Case {
    dir: std::path::PathBuf,
    note: Note,
}

impl Case {
    /// The recipe of the defaults: `centroid` auto, so profile scans are centroided and the notice is the note that says so.
    fn new(profiles: usize) -> Case {
        Case::with(profiles, mzlab_feat::lrscreen::Switch::Auto)
    }
    /// `--centroid off`: the profile points are kept and the warning stays.
    fn off(profiles: usize) -> Case {
        Case::with(profiles, mzlab_feat::lrscreen::Switch::Off)
    }
    /// The mislabelled file (`mzml_mislabelled`) with the given `centroid` switch.
    fn mislabelled(centroid: mzlab_feat::lrscreen::Switch) -> Case {
        Case::build(mzml_mislabelled(40), centroid)
    }
    fn with(profiles: usize, centroid: mzlab_feat::lrscreen::Switch) -> Case {
        Case::build(mzml(profiles, 40), centroid)
    }
    fn build(bytes: Vec<u8>, centroid: mzlab_feat::lrscreen::Switch) -> Case {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mzlab_fnote_{k}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (f, idx) = (dir.join("q1.mzML"), dir.join("0.mzidx"));
        std::fs::write(&f, bytes).unwrap();
        crate::build_index_of(&f, "", &idx, mzlab_core::budget_auto::native_index_budget())
            .unwrap();
        let mut index = crate::open(&idx).unwrap();
        let mut recipe = Recipe::for_index(&mut index).unwrap();
        recipe.screen.centroid = centroid;
        let note = note_of(&recipe, &mut index);
        Case { dir, note }
    }
    fn lines(&self) -> Vec<String> {
        lines("q1.mzML", &self.note)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn unit_resolution_profile_data_get_the_recipe_line_and_the_note_that_they_were_centroided() {
    let l = Case::new(40).lines();
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(
        l[0].starts_with("recipe q1.mzML: unit resolution (1 Da channels centred on n"),
        "{}",
        l[0]
    );
    assert!(
        l[0].ends_with("40 of 40 MS1 scans in profile mode"),
        "{}",
        l[0]
    );
    assert!(
        l[1].starts_with("note: q1.mzML: 40 of 40 MS1 scans are profile mode"),
        "{}",
        l[1]
    );
    assert!(l[1].ends_with("(note.features.centroided)"), "{}", l[1]);
}

#[test]
fn centroid_off_keeps_the_profile_warning() {
    let l = Case::off(40).lines();
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(
        l[1].starts_with("warning: q1.mzML: 40 of 40 MS1 scans are profile mode"),
        "{}",
        l[1]
    );
    assert!(l[1].ends_with("(warn.features.profileUnit)"), "{}", l[1]);
}

#[test]
fn centroided_unit_resolution_data_get_the_recipe_line_only() {
    let l = Case::new(0).lines();
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(
        l[0].ends_with("0 of 40 MS1 scans in profile mode"),
        "{}",
        l[0]
    );
}

#[test]
fn the_warning_starts_at_half_of_the_ms1_scans_profile() {
    // 19 of 40 is a mixed file below the share the recipe itself takes a per-point floor at; 20 of 40 is the first above it
    let below = Case::new(19).lines();
    assert_eq!(below.len(), 1, "{below:?}");
    assert!(below[0].ends_with("19 of 40 MS1 scans in profile mode"));
    let at = Case::new(20).lines();
    assert_eq!(at.len(), 2, "{at:?}");
    assert!(at[1].starts_with("note: q1.mzML: 20 of 40 MS1 scans are profile mode"));
    let off = Case::off(20).lines();
    assert_eq!(off.len(), 2, "{off:?}");
    assert!(off[1].starts_with("warning: q1.mzML: 20 of 40 MS1 scans are profile mode"));
}

#[test]
fn a_file_with_no_ms1_scan_has_no_notice() {
    let n = Note {
        unit: true,
        defect: 0.0,
        floor: 1.0,
        min_height: 3.0,
        profile: 0,
        scans: 0,
        notices: lr_note::notices_of(0, 0),
    };
    assert!(n.notices.is_empty());
    // no notice of the engine, but the reader is told why the file gives no row
    let said = lines("q1.mzML", &n);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("q1.mzML: no MS1 scan"), "{said:?}");
}

#[test]
fn the_notes_say_what_the_stderr_lines_say() {
    let c = Case::new(20);
    let t = notes_text(&[("q1.mzML".to_string(), c.note.clone())]);
    assert!(
        t.starts_with("{\"schema\":\"features-notes/1\",\"files\":[{\"file\":\"q1.mzML\",\"axis\":\"Da\",\"defect\":"),
        "{t}"
    );
    assert!(
        t.ends_with(
            ",\"profile_scans\":20,\"ms1_scans\":40,\"notices\":[{\"key\":\"note.features.centroided\",\"params\":{\"profile\":20,\"scans\":40}}]}]}\n"
        ),
        "{t}"
    );
    let off = notes_text(&[("q1.mzML".to_string(), Case::off(20).note.clone())]);
    assert!(off.ends_with("\"notices\":[{\"key\":\"warn.features.profileUnit\",\"params\":{\"profile\":20,\"scans\":40}}]}]}\n"), "{off}");
    let below = notes_text(&[("q1.mzML".to_string(), Case::new(19).note.clone())]);
    assert!(below.ends_with("\"notices\":[]}]}\n"), "{below}");
}

#[test]
fn a_ppm_axis_file_has_notes_without_a_notice() {
    let mut n = Case::new(40).note.clone();
    n.unit = false;
    n.notices.clear();
    assert!(lines("q1.mzML", &n).is_empty());
    let t = notes_text(&[("q1.mzML".to_string(), n)]);
    assert!(t.contains("\"axis\":\"ppm\""), "{t}");
    assert!(t.ends_with("\"notices\":[]}]}\n"), "{t}");
}

#[test]
fn a_ppm_axis_profile_file_says_only_its_notice_with_the_high_resolution_key() {
    let mut n = Case::new(40).note.clone();
    n.unit = false;
    n.notices = vec![lr_note::Notice {
        key: lr_note::CENTROIDED_HR,
        params: vec![("profile", 40), ("scans", 40)],
    }];
    let l = lines("q1.mzML", &n);
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(
        l[0].starts_with("note: q1.mzML: 40 of 40 MS1 scans are profile mode at high resolution"),
        "{}",
        l[0]
    );
    assert!(l[0].ends_with("(note.features.centroidedHr)"), "{}", l[0]);
}

/// A folder with the series `a.mzML` (all profile), `b.mzML` (centroid) and `c.mzML` (19 of 40 profile), in that order.
fn series() -> (std::path::PathBuf, Vec<std::path::PathBuf>) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mzlab_fseries_{k}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let files: Vec<_> = [("a", 40), ("b", 0), ("c", 19)]
        .iter()
        .map(|(n, p)| {
            let f = d.join(format!("{n}.mzML"));
            std::fs::write(&f, mzml(*p, 40)).unwrap();
            f
        })
        .collect();
    (d, files)
}

#[test]
fn the_notes_of_a_series_hold_one_entry_per_file_in_the_given_order() {
    let (d, files) = series();
    let tmp = d.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let labels = vec![String::new(); 3];
    crate::features_of(&files, &labels, "", &tmp).unwrap();
    let doc = mzlab_core::json::parse(&std::fs::read(tmp.join("0.notes.json")).unwrap()).unwrap();
    let list = doc.get("files").unwrap().arr();
    let got: Vec<(String, usize, usize)> = list
        .iter()
        .map(|e| {
            let n = |k: &str| e.get(k).and_then(|v| v.f64()).unwrap() as usize;
            (
                e.get("file").and_then(|v| v.str()).unwrap().to_string(),
                n("profile_scans"),
                e.get("notices").unwrap().arr().len(),
            )
        })
        .collect();
    // `tests/test_features_notes_schema.py` checks these two documents against their schemas
    if let Some(dir) = std::env::var_os("MZLAB_JSON_SAMPLES") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::copy(tmp.join("0.notes.json"), dir.join("features-notes.json")).unwrap();
        let mut index = crate::open(&tmp.join("0.mzidx")).unwrap();
        let (estimate, _) = estimate_of(&mut index, "a.mzML", &[]).unwrap();
        std::fs::write(dir.join("estimates.json"), estimate).unwrap();
    }
    let name = |n: &str| d.join(format!("{n}.mzML")).display().to_string();
    assert_eq!(
        got,
        vec![(name("a"), 40, 1), (name("b"), 0, 0), (name("c"), 19, 0)]
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_command_writes_the_notes_at_notes_or_beside_out_and_nothing_without_either() {
    let (d, files) = series();
    let mut args = vec!["features".to_string()];
    args.extend(files.iter().map(|f| f.display().to_string()));
    let plain = crate::execute(&args);
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    // a folder: the table and the notes in it
    let out = d.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let mut with = args.clone();
    with.extend(["--out".to_string(), out.display().to_string()]);
    let o = crate::execute(&with);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        std::fs::read(out.join("features.csv")).unwrap(),
        plain.stdout
    );
    let doc =
        mzlab_core::json::parse(&std::fs::read(out.join("features-notes.json")).unwrap()).unwrap();
    assert_eq!(
        doc.get("schema").and_then(|v| v.str()),
        Some("features-notes/1")
    );
    assert_eq!(doc.get("files").unwrap().arr().len(), 3);
    // `NAME/`: the folder is made, with the same two files
    let made = d.join("made");
    let mut with = args.clone();
    with.extend(["--out".to_string(), format!("{}/", made.display())]);
    let o = crate::execute(&with);
    assert_eq!(o.code, 0, "{}", o.stderr);
    for n in ["features.csv", "features-notes.json"] {
        assert_eq!(
            std::fs::read(made.join(n)).unwrap(),
            std::fs::read(out.join(n)).unwrap()
        );
    }
    // a file: NAME.notes.json beside it
    let table = d.join("t.csv");
    let mut with = args.clone();
    with.extend(["--out".to_string(), table.display().to_string()]);
    assert_eq!(crate::execute(&with).code, 0);
    assert_eq!(
        std::fs::read(d.join("t.notes.json")).unwrap(),
        std::fs::read(out.join("features-notes.json")).unwrap()
    );
    // --notes PATH: that path, with the table still on stdout; it wins over the place beside --out
    let named = d.join("named.json");
    let mut with = args.clone();
    with.extend(["--notes".to_string(), named.display().to_string()]);
    let o = crate::execute(&with);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(o.stdout, plain.stdout);
    assert_eq!(
        std::fs::read(&named).unwrap(),
        std::fs::read(out.join("features-notes.json")).unwrap()
    );
    let other = d.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let mut with = args.clone();
    with.extend([
        "--out".to_string(),
        other.display().to_string(),
        "--notes".to_string(),
        named.display().to_string(),
    ]);
    assert_eq!(crate::execute(&with).code, 0);
    assert!(!other.join("features-notes.json").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_notes_of_a_file_and_the_flow_estimate_carry_the_same_notices() {
    let c = Case::new(40);
    let f = c.dir.join("q1.mzML");
    crate::features_of(std::slice::from_ref(&f), &[String::new()], "", &c.dir).unwrap();
    let notes = std::fs::read_to_string(c.dir.join("0.notes.json")).unwrap();
    // the notices member of the only entry, as written, closes the document
    let at = notes.find("\"notices\":").unwrap() + "\"notices\":".len();
    let notices = notes[at..].trim_end().strip_suffix("}]}").unwrap();
    assert!(notices.starts_with("[{"), "{notes}");
    // the function behind the page's `flow_estimate` and the app's `flow run`
    let mut index = crate::open(&c.dir.join("0.mzidx")).unwrap();
    let (estimate, _) = estimate_of(&mut index, "q1.mzML", &[]).unwrap();
    assert!(
        estimate.contains(&format!("\"notices\":{notices}")),
        "{estimate}\n{notes}"
    );
}

#[test]
fn a_profile_label_on_sparse_ion_counts_is_reported_with_the_numbers_and_not_centroided() {
    use mzlab_feat::lrscreen::Switch;
    let auto = Case::mislabelled(Switch::Auto);
    let n = &auto.note.notices;
    assert_eq!(n.len(), 1, "{n:?}");
    assert_eq!(n[0].key, lr_note::LABEL_MISMATCH);
    assert_eq!(n[0].params[..2], [("profile", 40), ("scans", 40)]);
    let l = auto.lines();
    assert!(
        l[1].starts_with("warning: q1.mzML: 40 of 40 MS1 scans are labelled profile"),
        "{}",
        l[1]
    );
    assert!(l[1].ends_with("(warn.features.profileLabel)"), "{}", l[1]);
    // the user's word wins: `on` centroids it as before and keeps the ordinary note
    let on = Case::mislabelled(Switch::On);
    assert_eq!(on.note.notices[0].key, lr_note::CENTROIDED);
    // a real profile file is never taken for a mislabelled one
    assert_eq!(Case::new(40).note.notices[0].key, lr_note::CENTROIDED);
}

#[test]
fn a_series_with_a_blank_gets_the_hint_naming_the_filter() {
    let names: Vec<String> = ["dir/blank1.mzML", "dir/s1.mzML", "dir/s2.mzML"]
        .map(String::from)
        .to_vec();
    let h = blank_hint(&names).expect("hint");
    assert!(h.contains("1 of 3") && h.contains("blank1.mzML"), "{h}");
    assert!(
        h.contains("table.filter blank_ratio") && h.contains("table compare"),
        "{h}"
    );
}

#[test]
fn no_blank_or_only_blanks_gets_no_hint() {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(blank_hint(&v(&["s1.mzML", "s2.mzML"])).is_none());
    assert!(blank_hint(&v(&["blank1.mzML", "blank2.mzML"])).is_none());
    // a folder called blank does not make its files blanks
    assert!(blank_hint(&v(&["blank_runs/s1.mzML", "blank_runs/s2.mzML"])).is_none());
}

fn run(args: &[&str]) -> crate::Outcome {
    crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// An MRM file of the examples: chromatograms only, nothing for the commands that need spectra.
fn mrm() -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mzlab/web/esempi/");
    format!("{root}MRM-Sample-0min.mzML")
}

#[test]
fn a_file_without_spectra_is_said_and_not_left_as_an_empty_answer() {
    let o = run(&["features", &mrm()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(String::from_utf8(o.stdout).unwrap().lines().count(), 1);
    assert!(o.stderr.contains("no feature was found"), "{}", o.stderr);

    let o = run(&["estimate", &mrm()]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr.starts_with("error: nothing could be measured"),
        "{}",
        o.stderr
    );
    let v = mzlab_core::json::parse(&run(&["estimate", &mrm(), "--json"]).stdout).unwrap();
    let said = v
        .get("message")
        .and_then(mzlab_core::json::Value::str)
        .unwrap();
    assert!(said.starts_with("nothing could be measured"), "{said}");
}

/// A high-resolution mzML of 40 centroid MS1 scans: 60 noise points around `noise` counts, spread over the mass range, and one ion that elutes.
fn mzml_high(noise: f64) -> Vec<u8> {
    let mut w =
        MzmlWriter::with_options(Vec::new(), &Header::default(), Options::default()).unwrap();
    w.open_spectra(40).unwrap();
    for i in 0..40usize {
        let h = 900.0 * noise * (-0.5 * ((i as f64 - 20.0) / 4.0).powi(2)).exp();
        let mut points: Vec<(f64, f32)> = (0..60)
            .map(|k| {
                let r = ((i * 60 + k) * 7919 % 1000) as f64 / 1000.0;
                let y = noise * 10f64.powf(0.2 * (r - 0.5));
                (110.0137 + 13.1 * k as f64 + r, y as f32)
            })
            .collect();
        points.push((321.1234, (h + noise) as f32));
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.5 + 0.02 * i as f64,
            polarity: 1,
            filter: "FTMS + p ESI Full ms [100.0000-1000.0000]".into(),
            mz: points.iter().map(|p| p.0).collect(),
            intensity: points.iter().map(|p| p.1).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn a_file_far_under_the_constant_levels_gets_the_levels_of_its_noise() {
    let dir = tempfile::tempdir().unwrap();
    // the hint for the recipe `params`, and the rows of the table made with it
    let of = |noise: f64, params: &str| {
        let (f, idx) = (dir.path().join("a.mzML"), dir.path().join("a.mzidx"));
        std::fs::write(&f, mzml_high(noise)).unwrap();
        crate::build_index_of(&f, "", &idx, mzlab_core::budget_auto::native_index_budget())
            .unwrap();
        let mut index = crate::open(&idx).unwrap();
        let mut recipe = Recipe::for_index(&mut index).unwrap();
        let mut args = vec!["features".to_string(), f.display().to_string()];
        if !params.is_empty() {
            let v = mzlab_core::json::parse(params.as_bytes()).unwrap();
            let n = |k: &str| v.get(k).and_then(Value::f64).unwrap();
            (recipe.detect.floor, recipe.detect.min_height) = (n("floor"), n("min_height"));
            let p = dir.path().join("p.json");
            std::fs::write(&p, params).unwrap();
            args.extend(["--params".to_string(), p.display().to_string()]);
        }
        let note = note_of(&recipe, &mut index);
        let o = crate::execute(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let rows = String::from_utf8(o.stdout).unwrap().lines().count() - 1;
        (level_hint(&recipe, "a.mzML", &note, &mut index), rows)
    };
    let (hint, rows) = of(20.0, "");
    let hint = hint.expect("hint");
    assert_eq!(rows, 0, "{hint}");
    // the levels it gives are the ones that find the ion, and with them it is silent
    let given = &hint[hint.find('{').unwrap()..=hint.find('}').unwrap()];
    assert_eq!(of(20.0, given), (None, 1), "{given}");
    assert_eq!(of(5000.0, ""), (None, 1));
}
