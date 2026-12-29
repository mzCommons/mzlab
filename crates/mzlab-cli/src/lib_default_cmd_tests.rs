use mzlab_core::json::parse;

use crate::extract::tests::{dir, run, synthetic};

const CAT: &str = r#"{"format":"libraries/2","piece":4194304,"libraries":[
 {"id":"x-pos","name":"X ESI+","description":"Positive-mode spectra of X.","polarity":1,"size":20000000},
 {"id":"x-neg","name":"X ESI-","polarity":-1,"size":8000000},
 {"id":"std","name":"Standards","polarity":0,"size":40000}],"sources":[]}"#;

fn catalog(name: &str) -> (std::path::PathBuf, String) {
    let d = dir(name);
    let p = d.join("catalogo.json");
    std::fs::write(&p, CAT).unwrap();
    let s = p.to_string_lossy().into_owned();
    (d, s)
}

fn doc(o: crate::Outcome) -> mzlab_core::json::Value {
    assert_eq!(o.code, 0, "{}", o.stderr);
    parse(String::from_utf8(o.stdout).unwrap().trim().as_bytes()).unwrap()
}

#[test]
fn no_file_means_both_polarities_with_the_sizes_of_the_catalogue() {
    let (d, cat) = catalog("libdef_none");
    let v = doc(run(&["lib", "default", "--catalog", &cat]));
    assert_eq!(v.get("schema").unwrap().str(), Some("lib-default/1"));
    assert_eq!(
        (
            v.get("polarity").unwrap().str(),
            v.get("reason").unwrap().str()
        ),
        (Some("both"), Some("no_file"))
    );
    assert_eq!(v.get("total_bytes").unwrap().f64(), Some(28_040_000.0));
    // the one line of the catalogue comes with each package (empty when the catalogue has none)
    let text = |i: usize| {
        v.get("packages").unwrap().arr()[i]
            .get("description")
            .unwrap()
            .str()
            .map(str::to_string)
    };
    assert_eq!(text(0).as_deref(), Some("Positive-mode spectra of X."));
    assert_eq!(text(1).as_deref(), Some(""));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_ms2_scans_of_a_file_decide_and_the_answer_is_the_one_of_the_rule() {
    let Some(sd) = synthetic() else { return };
    let (d, cat) = catalog("libdef_file");
    let f = sd.join("B_MS2.mzML").to_string_lossy().into_owned();
    let v = doc(run(&[
        "lib",
        "default",
        &f,
        "--catalog",
        &cat,
        "--dry-run",
        "--json",
    ]));
    let n = |k: &str| v.get("ms2_scans").unwrap().get(k).unwrap().f64().unwrap();
    assert!(
        n("pos") + n("neg") + n("unknown") > 0.0,
        "the file has MS2 scans"
    );
    // the same counts through the rule give the same packages
    let counts = format!(
        r#"{{"files":1,"pos":{},"neg":{},"unknown":{},"gc_ei":false}}"#,
        n("pos"),
        n("neg"),
        n("unknown")
    );
    let want = mzlab_lib::pick::pick_json(CAT, &counts).unwrap();
    let o = run(&["lib", "default", &f, "--catalog", &cat]);
    assert_eq!(String::from_utf8(o.stdout).unwrap().trim(), want);
    let _ = std::fs::remove_dir_all(d);
    let _ = std::fs::remove_dir_all(sd);
}

#[test]
fn a_chemstation_gc_file_alone_gets_no_lc_package() {
    let (d, cat) = catalog("libdef_gc");
    let gc = d.join("DATA.MS");
    std::fs::write(&gc, [0x01, 0x32, 0, 0]).unwrap();
    let v = doc(run(&[
        "lib",
        "default",
        &gc.to_string_lossy(),
        "--catalog",
        &cat,
    ]));
    assert_eq!(
        (
            v.get("polarity").unwrap().str(),
            v.get("reason").unwrap().str()
        ),
        (Some("none"), Some("gc_ei"))
    );
    assert_eq!(v.get("packages").unwrap().arr().len(), 0);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn usage_and_input_errors_have_their_own_exit_codes() {
    let (d, cat) = catalog("libdef_err");
    assert_eq!(run(&["lib", "default"]).code, 2, "no --catalog");
    assert_eq!(
        run(&["lib", "default", "--catalog", "/nonexistent/c.json"]).code,
        4
    );
    assert_eq!(
        run(&["lib", "default", "/nonexistent/x.mzML", "--catalog", &cat]).code,
        4
    );
    let bad = d.join("bad.json");
    std::fs::write(&bad, "{}").unwrap();
    assert_eq!(
        run(&["lib", "default", "--catalog", &bad.to_string_lossy()]).code,
        4,
        "not a libraries/2 catalogue"
    );
    // the catalogue errors are keys of the language files, not literal text
    let missing = run(&[
        "lib",
        "default",
        "--catalog",
        "/nonexistent/c.json",
        "--json",
    ]);
    let stdout = String::from_utf8(missing.stdout).unwrap();
    let err = parse(stdout.trim().as_bytes()).unwrap();
    assert_eq!(
        err.get("error_key").unwrap().str(),
        Some("err.cli.libdefault.catalogue"),
        "{stdout}"
    );
    assert_eq!(run(&["lib", "default", "--bogus"]).code, 2);
    let h = run(&["lib", "default", "--help"]);
    assert_eq!(h.code, 0);
    assert!(String::from_utf8(h.stdout)
        .unwrap()
        .contains("lib-default/1"));
    let _ = std::fs::remove_dir_all(d);
}

/// The same answer for a GC-MS run of any maker: the word EI in the scan filters, or the source of the header when the scans have no filter (MSConvert).
#[test]
fn an_electron_ionisation_mzml_gets_no_lc_package() {
    let (d, cat) = catalog("libdef_ei");
    let run_with = |source: &str, filter: &str| {
        let filter = match filter {
            "" => String::new(),
            f => format!("<scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000512\" name=\"filter string\" value=\"{f}\"/></scan></scanList>"),
        };
        let text = format!(
            "<?xml version=\"1.0\"?><mzML xmlns=\"http://psi.hupo.org/ms/mzml\"><instrumentConfigurationList count=\"1\"><instrumentConfiguration id=\"IC1\"><componentList count=\"1\"><source order=\"1\">{source}</source></componentList></instrumentConfiguration></instrumentConfigurationList><run id=\"r\" defaultInstrumentConfigurationRef=\"IC1\"><spectrumList count=\"1\"><spectrum index=\"0\" id=\"scan=1\" defaultArrayLength=\"0\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/>{filter}<binaryDataArrayList count=\"0\"></binaryDataArrayList></spectrum></spectrumList></run></mzML>"
        );
        let f = d.join("run.mzML");
        std::fs::write(&f, text).unwrap();
        let f = f.to_string_lossy();
        let v = doc(run(&["lib", "default", &f, "--catalog", &cat]));
        v.get("reason").unwrap().str().map(str::to_string)
    };
    let cv = |acc: &str, name: &str| {
        format!("<cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{name}\" value=\"\"/>")
    };
    let (ei, esi) = (
        cv("MS:1000389", "electron ionization"),
        cv("MS:1000073", "electrospray ionization"),
    );
    assert_eq!(run_with(&ei, "").as_deref(), Some("gc_ei"));
    let thermo = "+ c EI Full ms [50.00-450.00]";
    assert_eq!(run_with("", thermo).as_deref(), Some("gc_ei"));
    assert_ne!(run_with(&esi, "").as_deref(), Some("gc_ei"));
    let lc = "+ p ESI Full ms [50.00-450.00]";
    assert_ne!(run_with(&esi, lc).as_deref(), Some("gc_ei"));
    let _ = std::fs::remove_dir_all(d);
}

/// An MSe run names no precursor in its fragment scans: they still tell the polarity.
#[test]
fn fragment_scans_without_a_precursor_decide_too() {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let (d, cat) = catalog("libdef_mse");
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(6).unwrap();
    for s in 0..6 {
        w.spectrum(&Spectrum {
            index: s,
            id: format!("function={} process=0 scan={}", s % 2 + 1, s / 2 + 1),
            level: if s % 2 == 0 { 1 } else { 2 },
            rt: s as f64 * 0.01,
            polarity: -1,
            mz: vec![150.5, 420.25],
            intensity: vec![800.0, 300.0],
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("mse.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    let v = doc(run(&[
        "lib",
        "default",
        &f.to_string_lossy(),
        "--catalog",
        &cat,
    ]));
    let scans = v.get("ms2_scans").unwrap();
    assert_eq!(scans.get("neg").unwrap().f64(), Some(3.0));
    assert_eq!(v.get("reason").unwrap().str(), Some("negative_only"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn offline_sources_match_every_menu_entry_and_accept_no_paths() {
    let out = run(&["lib", "sources"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let actual: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let page: serde_json::Value =
        serde_json::from_str(include_str!("../../../mzlab/web/librerie-pubbliche.json")).unwrap();
    assert_eq!(actual["schema"], "lib-sources/1");
    assert_eq!(actual["sources"], page["librerie"]);
    let entries = actual["sources"].as_array().unwrap();
    assert!(!entries.is_empty());
    for entry in entries {
        for field in ["nome", "formato", "licenza", "sito", "url"] {
            assert!(
                entry[field].as_str().is_some_and(|s| !s.is_empty()),
                "{field}"
            );
        }
    }
    for args in [
        &["lib", "sources", "synthetic.msp"][..],
        &["lib", "sources", "--catalog", "https://example.invalid/"],
        &["lib", "sources", "--out", "synthetic.json"],
    ] {
        assert_eq!(run(args).code, 2);
    }
}
