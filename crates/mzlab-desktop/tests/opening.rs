//! Files opened from outside (`src/opening.rs`): which arguments count, the queue, and the alternate notice «make mzLab the default app?».

use mzlab_desktop::libraries::{read_config, write_config, Config};
use mzlab_desktop::opening::{
    answer_notice, paths_from_args, record_launch, record_opening, NoticeAnswer, Pending,
};

fn s(x: &std::path::Path) -> String {
    x.to_string_lossy().into_owned()
}

#[test]
fn only_single_mzml_and_raw_files_are_taken() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    for n in ["a.mzML", "b.mzml", "c.RAW", "d.pdf", "e.dam"] {
        std::fs::write(d.join(n), b"x").unwrap();
    }
    // a Waters folder is taken from the command line (no OS associates it, but «Open with» and `mzlab <folder>` work)
    std::fs::create_dir(d.join("w.raw")).unwrap();
    std::fs::create_dir(d.join("x.d")).unwrap();
    std::fs::create_dir(d.join("plain")).unwrap();
    let args: Vec<String> = [
        "--flag",
        "a.mzML",
        "b.mzml",
        "c.RAW",
        "d.pdf",
        "e.dam",
        "w.raw",
        "x.d",
        "plain",
        "missing.mzML",
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    let got = paths_from_args(&args, Some(d));
    assert_eq!(
        got,
        vec![
            d.join("a.mzML"),
            d.join("b.mzml"),
            d.join("c.RAW"),
            d.join("w.raw"),
            d.join("x.d")
        ]
    );
    // an absolute path wins over the working directory
    let abs = vec![s(&d.join("a.mzML"))];
    assert_eq!(
        paths_from_args(&abs, Some(std::path::Path::new("/nowhere"))),
        vec![d.join("a.mzML")]
    );
    assert!(paths_from_args(&[], None).is_empty());
}

#[test]
fn second_launch_argv_skips_the_program_and_resolves_against_its_cwd() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("x.mzML"), b"x").unwrap();
    // what the single-instance plugin hands over: the program name first, then the relative file
    let argv: Vec<String> = ["mzlab", "x.mzML"].iter().map(|x| x.to_string()).collect();
    assert_eq!(
        paths_from_args(argv.get(1..).unwrap_or_default(), Some(d)),
        vec![d.join("x.mzML")]
    );
    assert!(paths_from_args([].as_slice(), Some(d)).is_empty());
}

#[test]
fn pending_queue_keeps_order_and_is_emptied_once() {
    let q = Pending::default();
    q.push(["/x/a.mzML".into(), "/x/b.mzML".into()]);
    q.push(["/x/a.mzML".into()]);
    assert_eq!(q.take().len(), 2);
    assert!(q.take().is_empty());
    // a page that did not finish its start gives back what it took, once, beside what came meanwhile
    q.push(["/x/c.mzML".into()]);
    q.put_back();
    assert_eq!(q.len(), 3);
    assert_eq!(q.take().len(), 3);
    q.put_back();
    q.put_back();
    assert_eq!(q.take().len(), 3);
}

#[test]
fn notice_comes_every_other_opening_until_a_final_answer() {
    let mut c = Config::default();
    let seq: Vec<bool> = (0..6).map(|_| record_opening(&mut c)).collect();
    assert_eq!(seq, [true, false, true, false, true, false]);
    // «No (not now)»: nothing changes
    answer_notice(&mut c, None);
    assert!(record_opening(&mut c));
    // «Don't ask again» stops for good, and so does «Yes»
    answer_notice(&mut c, Some(NoticeAnswer::Never));
    assert!((0..5).all(|_| !record_opening(&mut c)));
    // turning a type on in the settings ends the question too
    answer_notice(&mut c, Some(NoticeAnswer::Yes));
    assert!((0..5).all(|_| !record_opening(&mut c)));
}

#[test]
fn counter_and_answer_survive_in_the_config_file() {
    let t = tempfile::tempdir().unwrap();
    let mut c = read_config(t.path());
    record_opening(&mut c);
    answer_notice(&mut c, Some(NoticeAnswer::Yes));
    write_config(t.path(), &c).unwrap();
    assert_eq!(read_config(t.path()), c);
    assert_eq!(read_config(t.path()).risposta, Some(NoticeAnswer::Yes));
    // a config.json written before this existed still reads
    std::fs::write(t.path().join("config.json"), r#"{"esterne":true}"#).unwrap();
    let old = read_config(t.path());
    assert!(old.esterne && old.aperture == 0 && old.risposta.is_none());
}

#[test]
fn accepted_extensions_come_from_the_readers_registry() {
    let all = mzlab_desktop::opening::file_extensions();
    // every single-file reader extension is there, folder-only ones are not
    for e in [
        ".mzml", ".mzxml", ".raw", ".meth", ".wiff", ".qgd", ".lcd", ".cdf", ".nc",
    ] {
        assert!(all.iter().any(|x| x == e), "{e}");
    }
    assert!(!all.iter().any(|x| x == ".d"));
    let dlg = mzlab_desktop::opening::dialog_extensions();
    assert!(dlg.contains(&"MZXML".to_string()) && dlg.contains(&"mzxml".to_string()));
    assert!(dlg.iter().all(|x| !x.starts_with('.') && !x.contains('.')));
    assert!(dlg.contains(&"gz".to_string()));
}

/// `tauri.conf.json` (static) must list exactly the extensions derived from the registry.
#[test]
fn file_associations_in_tauri_conf_match_the_registry() {
    let conf =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&conf).unwrap();
    let mut got: Vec<String> = v["bundle"]["fileAssociations"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r["ext"].as_array().unwrap().iter())
        .map(|e| e.as_str().unwrap().to_ascii_lowercase())
        .collect();
    got.sort();
    assert_eq!(got, mzlab_desktop::opening::associated_extensions());
}

#[test]
fn mzxml_wiff_and_mzml_gz_files_are_taken_but_not_other_gz() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    for n in ["a.mzXML", "b.wiff", "c.mzML.gz", "e.mea.gz", "d.txt.gz"] {
        std::fs::write(d.join(n), b"x").unwrap();
    }
    let args: Vec<String> = ["a.mzXML", "b.wiff", "c.mzML.gz", "e.mea.gz"]
        .iter()
        .map(|x| x.to_string())
        .collect();
    assert_eq!(
        paths_from_args(&args, Some(d)),
        vec![
            d.join("a.mzXML"),
            d.join("b.wiff"),
            d.join("c.mzML.gz"),
            d.join("e.mea.gz")
        ]
    );
}

fn touch(d: &std::path::Path, names: &[&str]) {
    for n in names {
        std::fs::write(d.join(n), b"x").unwrap();
    }
}

#[test]
fn wiff_scan_opens_its_wiff_ignoring_case_with_spaces_and_non_ascii() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    touch(d, &["Campióne 1.WIFF", "Campióne 1.WIFF.scan"]);
    let plan = mzlab_desktop::opening::plan_from_paths([d.join("Campióne 1.WIFF.scan")]);
    assert_eq!(
        plan.files,
        vec![d.join("Campióne 1.WIFF"), d.join("Campióne 1.WIFF.scan")]
    );
    assert!(plan.refused.is_empty());
    // the .wiff scan name in another case than its .wiff
    touch(d, &["b.wiff", "b.WIFF.SCAN"]);
    let plan = mzlab_desktop::opening::plan_from_paths([d.join("b.WIFF.SCAN")]);
    assert_eq!(plan.files, vec![d.join("b.wiff"), d.join("b.WIFF.SCAN")]);
}

#[test]
fn wiff_alone_takes_its_scan_companion_along_once() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    touch(d, &["a.wiff", "a.wiff.scan", "n.wiff"]);
    let plan = mzlab_desktop::opening::plan_from_paths([d.join("a.wiff"), d.join("a.wiff.scan")]);
    assert_eq!(plan.files, vec![d.join("a.wiff"), d.join("a.wiff.scan")]);
    // no companion: the .wiff alone, no message
    let plan = mzlab_desktop::opening::plan_from_paths([d.join("n.wiff")]);
    assert_eq!(plan.files, vec![d.join("n.wiff")]);
    assert!(plan.refused.is_empty());
}

/// An injection of OpenLab with a mass spectrometer: the spectra lie beside the zip.
#[test]
fn a_dx_takes_its_spectra_along() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    touch(d, &["a.dx", "a.MSScan.bin", "a.MSPeak.bin", "b.MSScan.bin"]);
    let plan = mzlab_desktop::opening::plan_from_paths([d.join("a.dx")]);
    let all = ["a.dx", "a.MSScan.bin", "a.MSPeak.bin"].map(|n| d.join(n));
    assert_eq!(plan.files, all);
}

/// A Hiden MASsoft run is up to four files; a `.dat` of another maker goes alone.
#[test]
fn a_dat_takes_the_files_of_its_run_along() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    touch(d, &["a.dat", "a.scn", "a.EXP", "a.env", "b.dat", "b.env"]);
    let all = ["a.dat", "a.scn", "a.EXP", "a.env", "b.dat"].map(|n| d.join(n));
    let given = [d.join("a.dat"), d.join("b.dat")];
    assert_eq!(
        mzlab_desktop::opening::plan_from_paths(given.clone()).files,
        all
    );
    assert_eq!(mzlab_desktop::opening::with_image_half(given.to_vec()), all);
}

#[test]
fn scan_without_wiff_or_foreign_scan_is_refused_with_a_message() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    touch(d, &["lost.wiff.scan", "other.scan", "ok.mzML"]);
    let plan = mzlab_desktop::opening::plan_from_paths([
        d.join("lost.wiff.scan"),
        d.join("other.scan"),
        d.join("ok.mzML"),
    ]);
    assert_eq!(plan.files, vec![d.join("ok.mzML")]);
    assert_eq!(plan.refused, vec!["lost.wiff.scan", "other.scan"]);
}

#[test]
fn scan_is_associated_but_other_companions_and_nc_are_not() {
    let a = mzlab_desktop::opening::associated_extensions();
    assert!(a.contains(&"scan".to_string()) && a.contains(&"wiff".to_string()));
    assert!(!a.contains(&"nc".to_string()) && !a.contains(&"gz".to_string()));
}

/// `.ket` is one more row of the table: associated, routed as a drawing, never as data; folders are not associated.
#[test]
fn drawings_and_folder_datasets_are_routed() {
    use mzlab_desktop::opening::{
        associated_extensions, is_drawing, is_folder_dataset, plan_from_paths,
    };
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("m.KET"), b"{}").unwrap();
    std::fs::create_dir(d.join("A.D")).unwrap();
    assert!(is_drawing(&d.join("m.KET")) && !is_drawing(&d.join("none.ket")));
    assert!(is_folder_dataset(&d.join("A.D")) && !is_folder_dataset(&d.join("m.KET")));
    let a = associated_extensions();
    assert!(a.contains(&"ket".to_string()));
    assert!(
        !a.contains(&"d".to_string()),
        "folders cannot be associated"
    );
    let plan = plan_from_paths([d.join("m.KET"), d.join("A.D")]);
    assert_eq!(plan.files, vec![d.join("m.KET"), d.join("A.D")]);
    assert!(plan.refused.is_empty());
}

/// One `bundle.fileAssociations` list feeds the macOS plist, the Windows installer and the Linux .desktop/mime entries: `scan` is there, with the weakest claim.
#[test]
fn scan_row_in_tauri_conf_is_a_viewer_and_never_the_default() {
    let conf =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&conf).unwrap();
    let rows = v["bundle"]["fileAssociations"].as_array().unwrap();
    let r = rows
        .iter()
        .find(|r| r["ext"] == serde_json::json!(["scan"]))
        .expect("scan is registered");
    assert_eq!(r["role"], "Viewer");
    assert_eq!(r["rank"], "Alternate");
    assert!(r["mimeType"]
        .as_str()
        .unwrap()
        .starts_with("application/x-"));
}

/// The page in the app needs the WebKit of Safari 16.4 (SIMD `.wasm`), shipped from macOS 11: the bundle writes this as `LSMinimumSystemVersion`, so macOS 10.13-10.15 refuses the app with its own message.
#[test]
fn macos_bundle_declares_macos_11() {
    let conf =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&conf).unwrap();
    assert_eq!(v["bundle"]["macOS"]["minimumSystemVersion"], "11.0");
}

#[test]
fn several_pairs_and_repeats_open_each_pair_once_and_say_one_refusal_each() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    touch(
        d,
        &[
            "a b.wiff",
            "a b.wiff.scan",
            "c.wiff",
            "c.wiff.scan",
            "x.wiff.scan",
        ],
    );
    let plan = mzlab_desktop::opening::plan_from_paths([
        d.join("a b.wiff.scan"),
        d.join("a b.wiff"),
        d.join("c.wiff.scan"),
        d.join("x.wiff.scan"),
        d.join("x.wiff.scan"),
    ]);
    assert_eq!(
        plan.files,
        vec![
            d.join("a b.wiff"),
            d.join("a b.wiff.scan"),
            d.join("c.wiff"),
            d.join("c.wiff.scan")
        ]
    );
    let p = mzlab_desktop::opening::Pending::default();
    p.push_refused(plan.refused);
    assert_eq!(p.take_refused(), vec!["x.wiff.scan"]);
    assert!(p.take_refused().is_empty());
}

#[test]
fn question_at_start_comes_at_the_second_and_the_eighth_start_only() {
    let mut c = Config::default();
    let seq: Vec<bool> = (0..10).map(|_| record_launch(&mut c)).collect();
    assert_eq!(
        seq,
        [false, true, false, false, false, false, false, true, false, false]
    );
    let mut done = Config::default();
    answer_notice(&mut done, Some(NoticeAnswer::Never));
    assert!(
        (0..10).all(|_| !record_launch(&mut done)),
        "an answer for good stops it"
    );
}

#[test]
fn an_imzml_and_its_ibd_go_to_the_page_together_from_either_file() {
    use mzlab_desktop::opening::{plan_from_paths, with_image_half};
    let t = tempfile::tempdir().unwrap();
    let at = |n: &str| t.path().join(n);
    for n in [
        "Slide.imzML",
        "slide.IBD",
        "lone.imzML",
        "a.wiff",
        "a.wiff.scan",
    ] {
        std::fs::write(at(n), b"x").unwrap();
    }
    let both = [at("Slide.imzML"), at("slide.IBD")];
    assert_eq!(plan_from_paths([at("Slide.imzML")]).files, both);
    assert_eq!(plan_from_paths([at("slide.IBD")]).files, both);
    // picked or dropped in the window: the half that was not given comes too, once
    assert_eq!(with_image_half(vec![at("Slide.imzML")]), both);
    assert_eq!(with_image_half(both.to_vec()), both);
    let others = vec![at("lone.imzML"), at("a.wiff")];
    assert_eq!(with_image_half(others.clone()), others);
}

#[test]
fn a_run_of_an_axima_brings_its_counts_and_its_calibration() {
    use mzlab_desktop::opening::{plan_from_paths, with_image_half};
    let t = tempfile::tempdir().unwrap();
    let at = |n: &str| t.path().join(n);
    for n in ["Spot.run", "spot.RAW", "Spot.cal", "other.raw", "lone.run"] {
        std::fs::write(at(n), b"x").unwrap();
    }
    let sorted = |mut v: Vec<std::path::PathBuf>| {
        v.sort();
        v
    };
    let set = sorted(vec![at("Spot.run"), at("spot.RAW"), at("Spot.cal")]);
    assert_eq!(sorted(plan_from_paths([at("Spot.run")]).files), set);
    assert_eq!(sorted(with_image_half(vec![at("Spot.run")])), set);
    let alone = vec![at("lone.run"), at("other.raw")];
    assert_eq!(with_image_half(alone.clone()), alone);
}

#[test]
fn fastflight_opens_the_matching_traces_and_calibration_once() {
    use mzlab_desktop::opening::{plan_from_args, with_image_half};
    let t = tempfile::tempdir().unwrap();
    let at = |n: &str| t.path().join(n);
    for n in ["Spot.FFC", "spot.FFT", "Spot.mzcal", "other.fft"] {
        std::fs::write(at(n), b"x").unwrap();
    }
    let set = vec![at("Spot.FFC"), at("spot.FFT"), at("Spot.mzcal")];
    assert_eq!(plan_from_args(&["Spot.FFC"], Some(t.path())).files, set);
    assert_eq!(with_image_half(vec![at("Spot.FFC")]), set);
    assert_eq!(with_image_half(set.clone()), set);
    std::fs::remove_file(at("spot.FFT")).unwrap();
    assert_eq!(
        with_image_half(vec![at("Spot.FFC")]),
        [at("Spot.FFC"), at("Spot.mzcal")]
    );
}

#[test]
fn a_bruker_data_file_alone_opens_from_the_command_line() {
    use mzlab_desktop::opening::plan_from_args;
    let t = tempfile::tempdir().unwrap();
    let at = |n: &str| t.path().join(n);
    std::fs::write(at("S1.yep"), b"Yellop1.1 invented").unwrap();
    std::fs::write(at("S2.baf"), [0, 0, 0, 0, 9, 0, 160, 191, 0, 0]).unwrap();
    std::fs::write(at("notes.yep"), b"some other file").unwrap();
    let args = ["S1.yep", "S2.baf", "notes.yep", "gone.yep"];
    assert_eq!(
        plan_from_args(&args, Some(t.path())).files,
        [at("S1.yep"), at("S2.baf")]
    );
}
