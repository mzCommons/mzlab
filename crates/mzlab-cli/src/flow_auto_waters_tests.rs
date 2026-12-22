//! `flow auto` on a Waters Q-TOF file as msconvert writes it (#6625): a lock-mass function as MS2 scans, no analyzer. Each trait alone and both.
use std::path::PathBuf;

#[path = "../../mzlab-core/src/scantable/waters_fixture.rs"]
mod fixture;
use fixture::Waters;

const FILE: Waters = Waters {
    surveys: 60,
    every: 20,
    step: 0.013,
    declared: false,
};

/// Runs `flow auto --json` on the file: exit code, stdout, stderr.
fn auto(name: &str, w: Waters, preset: &str) -> (u8, String, String) {
    let dir = std::env::temp_dir().join(format!("mzlab-waters-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("s.mzML");
    std::fs::write(&file, w.mzml()).unwrap();
    let args = [&*file.to_string_lossy(), "--preset", preset, "--json"].map(String::from);
    let o = super::run(args.to_vec());
    std::fs::remove_dir_all(&dir).unwrap();
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

#[test]
fn each_trait_alone_and_both_get_the_high_resolution_preset() {
    let cases = [
        (
            "lock",
            Waters {
                declared: true,
                ..FILE
            },
        ),
        ("undeclared", Waters { every: 0, ..FILE }),
        ("both", FILE),
    ];
    for (name, w) in cases {
        let (code, out, _) = auto(name, w, "auto");
        assert_eq!(code, 0, "{name}: {out}");
        assert!(out.contains("\"preset\":\"hrms\""), "{name}: {out}");
        assert!(out.contains("\"acquisition\":\"full\""), "{name}: {out}");
    }
}

#[test]
fn a_low_resolution_file_and_a_real_mse_file_keep_their_plan() {
    let (_, low, _) = auto("low", Waters { step: 0.4, ..FILE }, "auto");
    assert!(low.contains("\"preset\":\"q1\""), "{low}");
    let (_, mse, _) = auto(
        "mse",
        Waters {
            every: 1,
            declared: true,
            ..FILE
        },
        "auto",
    );
    assert!(mse.contains("\"acquisition\":\"dia\""), "{mse}");
}

#[test]
fn when_every_file_is_left_out_the_message_says_which_and_why() {
    let (code, _, said) = auto("none", FILE, "dia");
    assert_eq!(code, crate::exit::DATA);
    assert!(
        said.contains("1 of 1 files left out") && said.contains("s.mzML: preset_mismatch"),
        "{said}"
    );
}
