//! `mzlab-cli trace image` on an invented raster: the image, its CSV, a file without places, the usage errors; a run of transitions.
use crate::execute;
use mzlab_core::json::parse;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use mzlab_core::scantable::{place, PIXEL, SECTION};

fn run(args: &[&str]) -> crate::Outcome {
    let words = ["trace", "image"].iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

/// Three scans of the pixels (4,2), (5,2) and (4,3); m/z 150.5 at 10, 20 and 30, m/z 300.25 at 10. `plain` leaves the places out.
fn write(name: &str, plain: bool) -> String {
    write_sections(name, plain, &[])
}

/// The same with the section of each scan.
fn write_sections(name: &str, plain: bool, sections: &[u8]) -> String {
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
        let mut params = match plain {
            true => Vec::new(),
            false => place(PIXEL, x, y).to_vec(),
        };
        params.extend(sections.get(i).map(|z| (SECTION.into(), z.to_string())));
        let extra = SpectrumExtra {
            params,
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
        share.starts_with("x,y,intensity,scan,raw\n4,2,0.5,0,10\n"),
        "{share}"
    );
    assert!(share.ends_with("\n4,3,0.75,2,30\n"), "{share}");
    let total = text(&run(&[&f, "--format", "csv"]));
    assert!(total.ends_with("4,3,40,2\n"), "{total}");
}

#[test]
fn a_section_is_chosen_and_the_first_one_says_there_are_others() {
    let f = write_sections("sections.mzML", false, &[2, 2, 5]);
    let o = run(&[&f, "--mz", "150.5", "--format", "csv"]);
    assert_eq!(text(&o), "x,y,intensity,scan\n4,2,10,0\n5,2,20,1\n");
    assert!(o.stderr.contains("2 sections: this is z=2"), "{}", o.stderr);
    let o = run(&[&f, "--mz", "150.5", "--z", "5", "--format", "csv"]);
    assert_eq!(text(&o), "x,y,intensity,scan\n4,3,30,2\n");
    assert!(!o.stderr.contains("sections"), "{}", o.stderr);
    assert_ne!(run(&[&f, "--z", "3"]).code, 0);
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
fn transitions(name: &str) -> String {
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
    let p = dir.join(name);
    std::fs::write(&p, w.finish().unwrap()).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn a_run_of_transitions_gives_one_of_them_or_their_sum() {
    let f = transitions("transitions.mzML");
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

#[test]
fn png_needs_an_output_separate_from_the_input() {
    let f = write("protected.mzML", false);
    let original = std::fs::read(&f).unwrap();
    assert_eq!(run(&[&f, "--format", "png"]).code, 2);
    assert_eq!(run(&[&f, "--format", "png", "--out", "-"]).code, 2);
    assert_ne!(run(&[&f, "--format", "png", "--out", &f]).code, 0);
    assert_eq!(std::fs::read(&f).unwrap(), original);
}

#[test]
fn cli_and_mcp_write_identical_png_files_for_scans_and_transitions() {
    use crate::cmd::mcp::{
        tests::{call, exit_of, server, text_of},
        Share,
    };
    use serde_json::json;

    let mut s = server("trace_image_png", Share::Summary);
    let mrm = transitions("png-mrm.mzML");
    let list = execute(&["file", "channels", &mrm].map(String::from));
    let channels = parse(&list.stdout).unwrap();
    let transition = channels
        .get("channels")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|c| c.get("id")?.str())
        .find(|id| id.starts_with("srm:"))
        .unwrap();
    for (file, name, channel) in [
        (write("png-scans.mzML", false), "scans", None),
        (mrm, "mrm", Some(transition)),
    ] {
        let input = format!("{name}.mzML");
        std::fs::copy(&file, s.root.join(&input)).unwrap();
        let out = s.root.join(format!("{name}-cli.png"));
        let mut args = vec![
            file.as_str(),
            "--format",
            "png",
            "--out",
            out.to_str().unwrap(),
            "--json",
        ];
        let target = format!("{name}-mcp.png");
        let mut flags = json!({"format":"png","out":target});
        if let Some(id) = channel {
            args.extend(["--id", id]);
            flags["id"] = json!(id);
        }
        let cli = text(&run(&args));
        let png = std::fs::read(out).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let request = json!({"args":[input],"flags":flags});
        let reply = call(&mut s, "trace_image", &request.to_string());
        assert_eq!(exit_of(&reply), 0.0, "{}", text_of(&reply));
        assert_eq!(std::fs::read(s.root.join(target)).unwrap(), png);
        for summary in [cli, text_of(&reply)] {
            let doc = parse(summary.as_bytes()).unwrap();
            assert_eq!(doc.get("format").unwrap().str(), Some("png"));
            assert_eq!(doc.get("bytes").unwrap().f64(), Some(png.len() as f64));
        }
    }
    std::fs::remove_dir_all(s.root).unwrap();
}
