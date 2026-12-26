//! `mzlab-cli trace image` on an invented raster: the image, its CSV, a file without places, the usage errors; a run of transitions.
use crate::execute;
use mzlab_core::json::parse;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use mzlab_core::scantable::{place, PIXEL};

fn run(args: &[&str]) -> crate::Outcome {
    let words = ["trace", "image"].iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

/// Three scans of the pixels (4,2), (5,2) and (4,3); m/z 150.5 at 10, 20 and 30, m/z 300.25 at 10. `plain` leaves the places out.
fn write(name: &str, plain: bool) -> String {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_image_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(3).unwrap();
    for (i, (x, y)) in [(4.0, 2.0), (5.0, 2.0), (4.0, 3.0)].into_iter().enumerate() {
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: i as f64,
            mz: vec![150.5, 300.25],
            intensity: vec![10.0 * (i + 1) as f32, 10.0],
            ..Spectrum::default()
        };
        let extra = SpectrumExtra {
            params: if plain {
                Vec::new()
            } else {
                place(PIXEL, x, y).to_vec()
            },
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
fn the_image_and_its_csv() {
    let f = write("image.mzML", false);
    let v = parse(text(&run(&[&f, "--mz", "150.5", "--da", "0.01", "--json"])).as_bytes()).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("ion-image/1"));
    assert_eq!(v.get("max").unwrap().f64(), Some(30.0));
    assert_eq!(v.get("unit").unwrap().str(), Some("px"));
    let csv = text(&run(&[&f, "--mz", "150.5", "--format", "csv"]));
    assert_eq!(csv, "x,y,intensity,scan\n4,2,10,0\n5,2,20,1\n4,3,30,2\n");
    let share = text(&run(&[
        &f, "--mz", "150.5", "--norm", "tic", "--format", "csv",
    ]));
    assert!(
        share.starts_with("x,y,intensity,scan\n4,2,0.5,0\n"),
        "{share}"
    );
    assert!(share.ends_with("\n4,3,0.75,2\n"), "{share}");
    let total = text(&run(&[&f, "--format", "csv"]));
    assert!(total.ends_with("4,3,40,2\n"), "{total}");
}

#[test]
fn a_file_without_places_is_a_data_error_and_a_wrong_option_usage() {
    let f = write("plain.mzML", true);
    let o = run(&[&f, "--mz", "150.5"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert!(o.stderr.contains("imaging"), "{}", o.stderr);
    let f = write("usage.mzML", false);
    for bad in [
        &["--da", "0.1"][..],
        &["--mz", "150.5", "--da", "0.1", "--ppm", "5"],
        &["--mz", "0"],
        &["--norm", "max"],
        &["--polarity", "x"],
    ] {
        let args: Vec<&str> = std::iter::once(f.as_str())
            .chain(bad.iter().copied())
            .collect();
        assert_eq!(run(&args).code, 2, "{bad:?}");
    }
    assert_eq!(run(&[&f, "--ms-level", "3"]).code, 1);
}

/// Four points of two transitions, 2 x 2 places of the stage.
fn transitions() -> String {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let all = [
        (
            "SRM SIC Q1=300.1 Q3=100.2 function=1 offset=0",
            [1.0, 2.0, 3.0, 4.0],
        ),
        (
            "SRM SIC Q1=310.1 Q3=110.2 function=1 offset=1",
            [10.0, 20.0, 30.0, 40.0],
        ),
        ("Aim X Position function=1", [1.5, 1.6, 1.5, 1.6]),
        ("Aim Y Position function=1", [0.5, 0.5, 0.6, 0.6]),
    ];
    w.open_chromatograms(all.len()).unwrap();
    for (index, (id, y)) in all.into_iter().enumerate() {
        let c = Chromatogram {
            index,
            id: id.into(),
            kind: if index < 2 {
                ChromKind::Srm
            } else {
                ChromKind::Analog
            },
            q1: None,
            q3: None,
            unit: "number of detector counts".into(),
            time: vec![0.1, 0.2, 0.3, 0.4],
            intensity: y.to_vec(),
        };
        w.chromatogram(&c).unwrap();
    }
    w.close_chromatograms().unwrap();
    let dir = std::env::temp_dir().join(format!("mzlab_cli_image_tr_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("transitions.mzML");
    std::fs::write(&p, w.finish().unwrap()).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn a_run_of_transitions_gives_one_of_them_or_their_sum() {
    let f = transitions();
    let head = "x,y,intensity,scan\n";
    let one = text(&run(&[&f, "--id", "srm:310.1>110.2", "--format", "csv"]));
    assert_eq!(
        one,
        format!("{head}1.5,0.5,10,0\n1.6,0.5,20,1\n1.5,0.6,30,2\n1.6,0.6,40,3\n")
    );
    let sum = text(&run(&[&f, "--format", "csv"]));
    assert!(sum.ends_with("1.6,0.6,44,3\n"), "{sum}");
    assert_eq!(sum, text(&run(&[&f, "--id", "tic", "--format", "csv"])));
    let v = parse(text(&run(&[&f, "--id", "srm:300.1>100.2"])).as_bytes()).unwrap();
    let q3 = v.get("transition").unwrap().get("q3").unwrap();
    assert_eq!(q3.f64(), Some(100.2));
    // no such channel, a trace that is no transition, an m/z of a run without scans, both at once
    for (args, code) in [
        (&["--id", "srm:1>2"][..], 5),
        (&["--id", "an:2"], 2),
        (&["--mz", "300.1"], 2),
        (&["--id", "tic", "--mz", "300.1"], 2),
    ] {
        let all: Vec<&str> = std::iter::once(f.as_str())
            .chain(args.iter().copied())
            .collect();
        assert_eq!(run(&all).code, code, "{args:?}");
    }
}
