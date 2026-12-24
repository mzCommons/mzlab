//! `flow signals` on an invented `.mzfeatf`: the text of the engine, `--top`, the exit codes.

use mzlab_core::json::parse;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_file, Origin, Slice};
use mzlab_feat::table::FileFeatures;

fn cli(args: &[&str]) -> crate::Outcome {
    let all: Vec<String> = ["flow", "signals"]
        .iter()
        .chain(args)
        .map(|x| x.to_string())
        .collect();
    crate::execute(&all)
}

/// Three signals of the file `run_a.mzML`.
fn stored() -> Vec<u8> {
    let mut f = FileFeatures {
        dt: 1.0,
        ..FileFeatures::default()
    };
    for (mz, rt, area) in [(100.0, 9.0, 5e5), (150.0, 4.0, 1e3), (200.0, 2.5, 7e6)] {
        f.mz.push(mz);
        f.rt.push(rt);
        f.left.push(rt - 0.1);
        f.right.push(rt + 0.1);
        f.apex.push(0);
        f.scan_lo.push(0);
        f.scan_hi.push(1);
        f.area.push(area);
        f.height.push(1e4);
        f.npts.push(5);
        f.flags.push(0);
        f.iso_group.push(0);
        f.charge.push(0);
        f.shape.push(1.0);
        f.snr.push(9.0);
        f.fwhm.push(1.0);
        f.asym.push(1.0);
        f.gaps.push(0);
        f.qreason.push(0);
        f.ms2_n.push(0);
        f.purity.push(-1.0);
        f.area_win.push(1.0);
        f.family_id.push(0);
        f.role.push(0);
        f.alt.push(0);
    }
    let o = Origin {
        inputs: vec![("run_a.mzML".into(), "a".into())],
        ..Origin::default()
    };
    write_file(&f, &Recipe::default(), &o)
}

#[test]
fn the_signals_of_a_file_and_the_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("det-run_a.mzfeatf");
    let bytes = stored();
    std::fs::write(&at, &bytes).unwrap();
    let path = at.to_str().unwrap();

    let all = cli(&[path]);
    assert_eq!(all.code, 0, "{}", all.stderr);
    let size = bytes.len() as u64;
    let engine = mzlab_feat::signals::signals_json(&mut Slice(&bytes), size, 400).unwrap();
    assert_eq!(all.stdout, (engine + "\n").into_bytes());

    let two = parse(&cli(&[path, "--top", "2", "--json"]).stdout).unwrap();
    assert_eq!(two.get("count").and_then(|c| c.f64()), Some(3.0));
    assert_eq!(two.get("mz").unwrap().arr().len(), 2);

    assert_eq!(cli(&[]).code, 2);
    assert_eq!(cli(&[path, "--top", "0"]).stdout, all.stdout);
    assert_eq!(cli(&[path, "--top", "x"]).code, 2);
    assert_eq!(cli(&[path, path]).code, 2);
    assert_eq!(
        cli(&[dir.path().join("no.mzfeatf").to_str().unwrap()]).code,
        4
    );
    let other = dir.path().join("other.mzfeatf");
    std::fs::write(&other, "no").unwrap();
    assert_eq!(cli(&[other.to_str().unwrap()]).code, 4);
}
