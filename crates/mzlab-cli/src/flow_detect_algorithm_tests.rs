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
            "990a28d3518d48ac0e9821d6d2cfabec35a72e3a5416747e82d2a72be6aa8d4e",
        ),
        (
            "det-s_t010.mzfeatf",
            "df96850ad8c811071988d805ab4d12096810a3c4e2dab1215b9328eb8eefa998",
        ),
        (
            "det-s_t030.mzfeatf",
            "e44b05b99397b44e5bd8f46689c0b4c7ac2d5e1640f89f0efb0d0ffda19f453f",
        ),
        (
            "gap.mzfeat",
            "24fe234976a3dc95960cac38f5534ea25ede66680ae6bdc919886e62b8d8241d",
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
            "cd51bfa9b220235062ce075b4760f5f5f3bd36e10f9ed772f63160602a522af2",
        ),
        (
            "det-s_t010.mzfeatf",
            "5fa751d27fae0da941e08c4c3d40387419a84278a38c3587685ae762c3d740f4",
        ),
        (
            "det-s_t030.mzfeatf",
            "1e43f358329c603cbf851602f11da33c7edccd8552f8f84d9180402e01473cfd",
        ),
        (
            "gap.mzfeat",
            "3c7de9d8aaa6f95c1a41d32458f94294842e0594d5dd3776b57567bd5dbb02d0",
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
