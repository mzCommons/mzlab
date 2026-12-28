//! `mzlab-cli trace mobility` on an invented run: two ions of one m/z parted by the mobility, the map, the CSV, the usage errors.
use crate::execute;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Frame, Header, MzmlWriter, SpectrumExtra};

fn run(args: &[&str]) -> crate::Outcome {
    let words = ["trace", "mobility"].iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

/// Two scans at 1 and 2 min; m/z 150.5 at 0.8 and 1.1, m/z 300.25 at 1. `plain` leaves the mobility out.
fn write(name: &str, plain: bool) -> String {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_mobility_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(2).unwrap();
    for i in 1..=2 {
        let s = Spectrum {
            id: format!("scan={i}"),
            level: 1,
            rt: f64::from(i),
            mz: vec![150.5, 300.25],
            intensity: vec![30.0, 5.0],
            ..Spectrum::default()
        };
        let frame = Frame {
            mz: vec![150.5, 150.5, 300.25],
            intensity: vec![10.0, 20.0, 5.0].into(),
            mobility: vec![0.75, 1.125, 1.0].into(),
            array: 0,
            curve: None,
        };
        let extra = SpectrumExtra {
            frame: (!plain).then_some(frame),
            ..SpectrumExtra::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let p = dir.join(name);
    std::fs::write(&p, w.finish().unwrap()).unwrap();
    p.to_string_lossy().into_owned()
}

fn text(o: &crate::Outcome) -> String {
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn the_mobilogram_and_its_csv() {
    let f = write("ion.mzML", false);
    let t = text(&run(&[&f, "--mz", "150.5", "--da", "0.01", "--json"]));
    assert!(
        t.starts_with("{\"schema\":\"mobilogram/1\",\"unit\":\"k0\""),
        "{t}"
    );
    assert!(
        t.contains("\"apex\":{\"mob\":1.125,\"y\":40,\"width\":null},\"mob\":[0.75,1,1.125],\"y\":[20,0,40]"),
        "{t}"
    );
    let c = text(&run(&[&f, "--mz", "150.5", "--rt", "1", "--format", "csv"]));
    assert_eq!(c, "mobility,intensity\n0.75,10\n1,0\n1.125,20\n");
}

#[test]
fn the_map_and_its_csv() {
    let f = write("map.mzML", false);
    let args = [
        f.as_str(),
        "--mz-range",
        "100,400",
        "--set",
        "nmz=3,nmob=100",
    ];
    let v = mzlab_core::json::parse(text(&run(&args)).as_bytes()).unwrap();
    let n = |k: &str| v.get(k).unwrap().f64();
    assert_eq!(
        (n("nmz"), n("nmob"), n("sum")),
        (Some(3.0), Some(3.0), Some(70.0))
    );
    let c = text(&run(&[&args[..], &["--format", "csv"]].concat()));
    assert_eq!(
        c,
        "mz,mobility,intensity\n150,0.75,20\n350,1,10\n150,1.125,40\n"
    );
}

#[test]
fn a_band_has_the_chromatogram_of_one_ion_and_its_spectrum() {
    let f = write("band.mzML", false);
    let ion = [f.as_str(), "--mz", "150.5", "--da", "0.01", "--band"];
    let v = mzlab_core::json::parse(text(&run(&[&ion[..], &["1.05,1.2"]].concat())).as_bytes());
    assert_eq!(
        v.unwrap().get("schema").unwrap().str(),
        Some("mobility-trace/1")
    );
    let csv = |band: &str| text(&run(&[&ion[..], &[band, "--format", "csv"]].concat()));
    assert_eq!(csv("1.05,1.2"), "rt_min,intensity\n1,20\n2,20\n");
    assert_eq!(csv("0.7,0.8"), "rt_min,intensity\n1,10\n2,10\n");
    let s = text(&run(&[&f, "--band", "0.9,1.2", "--format", "csv"]));
    assert_eq!(s, "mz,intensity\n150.5,40\n300.25,10\n");
}

#[test]
fn a_file_without_mobility_is_a_data_error_and_wrong_options_are_usage() {
    let (f, plain) = (write("ok.mzML", false), write("plain.mzML", true));
    let o = run(&[&plain, "--json"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert!(String::from_utf8_lossy(&o.stdout).contains("err.mobility.none"));
    assert_eq!(run(&[&f, "--ms-level", "2"]).code, 1);
    for bad in [
        &["--da", "0.1"][..],
        &["--mz", "150", "--mz-range", "1,2"],
        &["--mz", "150", "--da", "0.1", "--ppm", "5"],
        &["--mz-range", "100"],
        &["--set", "nmz=0"],
        &["--band", "1"],
        &["--band", "0.8,1", "--set", "nmz=4"],
        &["--polarity", "x"],
    ] {
        assert_eq!(run(&[&[f.as_str()], bad].concat()).code, 2, "{bad:?}");
    }
    assert_eq!(run(&["/no/such.mzML"]).code, 4);
    assert_eq!(run(&["--help"]).code, 0);
}

#[test]
fn with_the_charge_the_apex_has_its_ccs() {
    let f = write("ccs.mzML", false);
    let ask = [f.as_str(), "--mz", "150.5", "--rt", "1", "--set"];
    let o = text(&run(&[&ask[..], &["z=2,gas=He,temp=300"]].concat()));
    let v = mzlab_core::json::parse(o.as_bytes()).unwrap();
    let apex = v.get("apex").unwrap();
    let k0 = apex.get("mob").unwrap().f64().unwrap().to_string();
    let set = format!("z=2,gas=He,temp=300,k0={k0}");
    let alone = crate::execute(&["ion", "ccs", "150.5", "--set", &set].map(String::from));
    let alone = mzlab_core::json::parse(text(&alone).as_bytes()).unwrap();
    let ccs = |v: &mzlab_core::json::Value| v.get("ccs").unwrap().f64();
    assert_eq!(ccs(apex), ccs(&alone));
    assert_eq!(run(&[&ask[..], &["nmz=3"]].concat()).code, 2);
    assert_eq!(run(&[&f, "--set", "z=2"]).code, 2);
}
