//! `mzlab-cli trace image` on an invented raster: the image, its CSV, a file without places, the usage errors.
use crate::execute;
use mzlab_core::json::parse;
use mzlab_core::mzml::Spectrum;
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
            params: (!plain)
                .then(|| place(PIXEL, x, y).to_vec())
                .unwrap_or_default(),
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
