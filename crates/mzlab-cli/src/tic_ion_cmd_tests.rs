//! `mzlab-cli trace tic-ion` on an invented run: the ion that elutes, a list of times, the bytes of the engine, the usage errors.
use crate::execute;
use mzlab_core::json::parse;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::{Query, Routes};

fn run(args: &[&str]) -> crate::Outcome {
    let words = ["trace", "tic-ion"].iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

/// 100 scans of 0.02 min: m/z 200.1 always at 500 counts, m/z 350.2 a peak of 300 at 1 min.
fn bytes() -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(100).unwrap();
    for i in 0..100 {
        let t = 0.02 * i as f64;
        let peak = 300.0 * (-((t - 1.0) / 0.05).powi(2) / 2.0).exp();
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: t,
            mz: vec![200.1, 350.2],
            intensity: vec![500.0 + (i % 3) as f32, peak as f32],
            ..Spectrum::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn the_command_gives_the_bytes_of_the_engine() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_ticion_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("run.mzML");
    let b = bytes();
    std::fs::write(&file, &b).unwrap();
    let f = file.to_string_lossy().into_owned();

    let mut src = b.clone();
    let p = mzlab_core::upload::prepare(&mut src, b.len() as u64, "run.mzML").unwrap();
    let idx = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0;
    let n = idx.len() as u64;
    let mut r = Routes::new(mzlab_core::idxread::Index::open(idx, n).unwrap());
    let mut engine = |q: &str| {
        let q = Query::parse(q);
        r.mzml_route("/api/tic_ion", &q, &mut src).unwrap().unwrap()
    };

    let one = run(&[&f, "--rt", "1", "--json"]);
    assert_eq!(one.code, 0, "{}", one.stderr);
    let one = String::from_utf8(one.stdout).unwrap();
    assert_eq!(one, engine("k=0&rt=1&level=1") + "\n");
    let v = parse(one.as_bytes()).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("tic-ion/1"));
    assert_eq!(v.get("ion").unwrap().get("mz").unwrap().f64(), Some(350.2));

    let two = run(&[&f, "--rt", "1,0.3", "--set", "hr=0"]);
    let want = format!("[{},{}]\n", engine("rt=1&hr=0"), engine("rt=0.3&hr=0"));
    assert_eq!(String::from_utf8(two.stdout).unwrap(), want);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn usage_errors_exit_with_2() {
    for a in [
        &[][..],
        &["a.mzML"],
        &["a.mzML", "b.mzML", "--rt", "1"],
        &["a.mzML", "--rt", "x"],
        &["a.mzML", "--rt", "1", "--set", "hr=2"],
        &["a.mzML", "--rt", "1", "--polarity", "0"],
    ] {
        assert_eq!(run(a).code, 2, "{a:?}");
    }
    assert_eq!(run(&["/nonexistent/x.mzML", "--rt", "1"]).code, 4);
    assert_eq!(run(&["--help"]).code, 0);
}
