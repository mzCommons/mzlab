//! The `algorithm` slot of `features.detect` on the synthetic fixture of `flow_run_tests`: the parameters of the trace stage are common to every algorithm; `branches`: the recipe
//! text of the browser pool over a plan with two branches.

use mzlab_core::budget::sha256_hex;

use crate::flow_run_tests::{fixture, flow_run, folder, p};

/// The floor and the minimum height of the unit profile as plan values.
const LEVELS: &[&str] = &["det.floor=3000", "det.min_height=7000", "gap.floor=3000"];

fn run(tag: &str, set: &[&str]) -> Vec<(String, Vec<u8>)> {
    let (dir, _) = fixture(tag);
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let mut args = vec![p(&plan), "--in", p(&data), "--out", p(&out)];
    for s in set {
        args.extend(["--set", s]);
    }
    let o = flow_run(&args);
    assert_eq!(o.code, 0, "{set:?}: {}", o.stderr);
    let files = folder(&out);
    let _ = std::fs::remove_dir_all(&dir);
    files
}

fn sha(files: &[(String, Vec<u8>)], name: &str) -> String {
    let f = files
        .iter()
        .find(|f| f.0 == name)
        .unwrap_or_else(|| panic!("{name} is not in the run folder"));
    // the version of the crate is not part of the pinned bytes: a version bump must not move these hashes
    sha256_hex(&crate::tests::version_free::version_free(&f.1))
}

/// The default run (the algorithm `masstrace`, every parameter at its default) writes these bytes; moving a parameter between the descriptor of the
/// step and that of an algorithm must not change them, nor the name of the file. The fixture is a unit-resolution file, so its recipe text carries the
/// noise gate of the unit recipe (`min_snr`).
#[test]
fn the_default_detection_is_byte_identical_to_the_one_before_the_scope_moved() {
    // the unit-profile levels written as the user's own values: the bytes pinned here are those of the constants, not of the measured levels (`lr_measured.rs`)
    let files = run("default", LEVELS);
    for (name, expected) in [
        (
            "det-s_t000.mzfeatf",
            "3ca20e05b2524d0b98c11248f19b58c23bc605fe7a63b0aa2cb70e1987df93e8",
        ),
        (
            "det-s_t010.mzfeatf",
            "fccb91846fdc548554fc2bea4abbd33f6dbb43c24aea16b336e0288357b3c7e8",
        ),
        (
            "det-s_t030.mzfeatf",
            "5bd2bbaebe722aeb46441de9696ec4f46575659bd37334f14e8c824df1f58798",
        ),
        (
            "gap.mzfeat",
            "7ba771300910909c780acbfdb0170d5dcc8f6d34885c2a15a3ecaaa7afbfcb0d",
        ),
    ] {
        assert_eq!(sha(&files, name), expected, "{name}");
    }
}

/// With the two noise gates set to 0 the unit recipe writes the bytes it wrote before them: the gates drop no row of this fixture and the recipe text
/// has no field for a gate that is off.
#[test]
fn the_noise_gates_off_write_the_bytes_of_the_recipe_without_them() {
    let files = run(
        "gates_off",
        &[
            "det.min_width=0",
            "det.min_snr=0",
            "det.floor=3000",
            "det.min_height=7000",
            "gap.floor=3000",
        ],
    );
    for (name, expected) in [
        (
            "det-s_t000.mzfeatf",
            "eb3cd0c2fcc9dccf1bacb67e453876177522f47dde6347dd0620d1427de6650a",
        ),
        (
            "det-s_t010.mzfeatf",
            "36dc22736f84655c33453ef3e98a0badf92beb993759b0d050115b98ea256d75",
        ),
        (
            "det-s_t030.mzfeatf",
            "ce8c57a38ba15d997ae4497c70af06a5187d9bc49ae647de66c0927410913cf9",
        ),
        (
            "gap.mzfeat",
            "617c08292ccc46d5cadc07096f2b2af7a1d4fdfe20dfa0feeea9cc5fb2358c32",
        ),
    ] {
        assert_eq!(sha(&files, name), expected, "{name}");
    }
}

/// `min_points`, `max_gap`, `long_trace` and `merge_overlap` act on the traces whatever peak model follows, so every algorithm can set them.
#[test]
fn the_trace_parameters_can_be_set_with_every_algorithm() {
    let plain = run("cw_default", &["det.algorithm=centwave"]);
    let strict = run(
        "cw_strict",
        &["det.algorithm=centwave", "det.min_points=40"],
    );
    assert_ne!(
        sha(&strict, "gap.mzfeat"),
        sha(&plain, "gap.mzfeat"),
        "min_points reaches the result with centwave"
    );
    let as_run = String::from_utf8(
        strict
            .iter()
            .find(|f| f.0 == "plan.json")
            .unwrap()
            .1
            .clone(),
    )
    .unwrap();
    assert!(as_run.contains("\"min_points\":40"), "{as_run}");
    for set in [
        "det.max_gap=1",
        "det.long_trace=200",
        "det.merge_overlap=0.5",
    ] {
        run("cw_other", &["det.algorithm=centwave", set]);
    }
    run("mt_strict", &["det.min_points=40"]);
}

mod branches;
mod lineage;
