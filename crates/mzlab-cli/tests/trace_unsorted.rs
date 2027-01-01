//! A file whose spectra are not in time order (an MGF sorted by precursor m/z) gives every trace by time (#10619). Invented numbers only.

use std::process::Command;

/// `(rt, y)` of the CSV `mzlab-cli ARGS` answers.
fn trace(args: &[&str]) -> Vec<(f64, f64)> {
    let out = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let number = |t: &str| t.parse::<f64>().unwrap();
    text.lines()
        .skip(1)
        .map(|l| l.split_once(',').unwrap())
        .map(|(a, b)| (number(a), number(b)))
        .collect()
}

#[test]
fn the_traces_of_an_mgf_sorted_by_mass_are_in_time_order() {
    let dir = std::env::temp_dir().join(format!("mzlab-unsorted-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("by-mass.mgf");
    // (precursor, seconds, intensity of the peak at 150): listed by mass, the times go down and up
    let blocks: String = [(250.1, 300, 30), (250.2, 60, 10), (250.3, 180, 20)]
        .iter()
        .map(|(mz, s, y)| {
            format!("BEGIN IONS\nPEPMASS={mz}\nCHARGE=1+\nRTINSECONDS={s}\n150.0 {y}\nEND IONS\n")
        })
        .collect();
    std::fs::write(&file, blocks).unwrap();
    let file = file.to_str().unwrap();
    let by_time = vec![(1.0, 10.0), (3.0, 20.0), (5.0, 30.0)];
    for id in ["tic", "bpc", "ms:ms2 250"] {
        let got = trace(&["trace", "chrom", file, "--id", id, "--format", "csv"]);
        assert_eq!(got, by_time, "{id}");
    }
    let xic = [
        "trace",
        "xic",
        file,
        "--mz",
        "150",
        "--da",
        "0.5",
        "--ms-level",
        "2",
        "--format",
        "csv",
    ];
    assert_eq!(trace(&xic), by_time);
    // the smoothing takes the neighbours in time, not in the file
    let smoothed = trace(&[&xic[..], &["--smooth", "3"]].concat());
    assert_eq!(
        smoothed.iter().map(|p| p.0).collect::<Vec<_>>(),
        [1.0, 3.0, 5.0]
    );
    assert!(smoothed.windows(2).all(|w| w[0].1 < w[1].1), "{smoothed:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
