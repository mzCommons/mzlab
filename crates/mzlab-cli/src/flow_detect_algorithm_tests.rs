//! The `algorithm` slot of `features.detect` on the synthetic fixture of `flow_run_tests`: the parameters of the trace stage are common to every algorithm; `branches`: the recipe
//! text of the browser pool over a plan with two branches.

use mzlab_core::budget::sha256_hex;

use crate::flow_run_tests::{fixture, flow_run, folder, p};

/// The floor and the minimum height of the unit profile as plan values.
const LEVELS: &[&str] = &[
    "det.floor=3000",
    "det.min_height=7000",
    "det.min_sigma=0",
    "gap.floor=3000",
];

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
    // and the areas down to zero, as every run measured them when the bytes were pinned
    let files = run("default", &[LEVELS, &["det.area_base=zero"]].concat());
    for (name, expected) in [
        (
            "det-s_t000.mzfeatf",
            "5109b60de78750eddd88e4c77b55680839c33396fe97743a2b6fdff5300ac501",
        ),
        (
            "det-s_t010.mzfeatf",
            "fcc968f31a40aeb1248ec3d9487fae1d2a32ef03117d63da128268c230766c60",
        ),
        (
            "det-s_t030.mzfeatf",
            "722c1738c45c75b188ea8f14dce844e0aa241eaaef688ca62c78dee894cfcf3e",
        ),
        (
            "gap.mzfeat",
            "ae7375b328919cd7b107a3fdb31f61b48fac314eeab66f527bf39c174c0e295c",
        ),
    ] {
        assert_eq!(sha(&files, name), expected, "{name}");
    }
}

/// With the noise gates set to 0 the unit recipe writes the bytes it wrote before them: the gates drop no row of this fixture and the recipe text
/// has no field for a gate that is off.
#[test]
fn the_noise_gates_off_write_the_bytes_of_the_recipe_without_them() {
    let files = run(
        "gates_off",
        &[
            "det.min_width=0",
            "det.min_snr=0",
            "det.min_sigma=0",
            "det.area_base=zero",
            "det.floor=3000",
            "det.min_height=7000",
            "gap.floor=3000",
        ],
    );
    for (name, expected) in [
        (
            "det-s_t000.mzfeatf",
            "2a8c18c2ab2e43ff9033584f2e6b27ff864087680354c21d4b4f3bfe981b32d9",
        ),
        (
            "det-s_t010.mzfeatf",
            "a1979805277a69082ef40b86086232d2119a3e65ab8563753ad3267912767b0c",
        ),
        (
            "det-s_t030.mzfeatf",
            "2d1c26a948dc7efba79e25d6fac9442b48dd67c281c87caa53ae9bab3bc04339",
        ),
        (
            "gap.mzfeat",
            "7300d6146731800409b371ac17d28800b0e13a5214d8f70ce26457a0b9094095",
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
