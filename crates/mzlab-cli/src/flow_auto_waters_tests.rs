//! `flow auto` on a Waters Q-TOF file as msconvert writes it (#6625): a lock-mass function as MS2 scans, no analyzer. Each trait alone and both.
use std::path::PathBuf;

#[path = "../../mzlab-core/src/scantable/waters_fixture.rs"]
mod fixture;
use fixture::Waters;

const FILE: Waters = Waters {
    surveys: 60,
    every: 20,
    step: 0.013,
    energy: Some(6.0),
    reference: true,
    declared: false,
};

/// Runs `flow auto --json` on the file: exit code and stdout.
fn auto(name: &str, w: Waters, preset: &str) -> (u8, String) {
    let dir = std::env::temp_dir().join(format!("mzlab-waters-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("s.mzML");
    std::fs::write(&file, w.mzml()).unwrap();
    let args = [&*file.to_string_lossy(), "--preset", preset, "--json"].map(String::from);
    let o = super::super::run(args.to_vec());
    std::fs::remove_dir_all(&dir).unwrap();
    (o.code, String::from_utf8(o.stdout).unwrap())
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
        let (code, out) = auto(name, w, "auto");
        assert_eq!(code, 0, "{name}: {out}");
        assert!(out.contains("\"preset\":\"hrms\""), "{name}: {out}");
        assert!(out.contains("\"acquisition\":\"full\""), "{name}: {out}");
    }
}

#[test]
fn a_low_resolution_file_and_a_real_mse_file_keep_their_plan() {
    let (_, low) = auto("low", Waters { step: 0.4, ..FILE }, "auto");
    assert!(low.contains("\"preset\":\"q1\""), "{low}");
    let (_, mse) = auto(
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

/// MSe scans thinned to 6 for 60 survey scans are DIA, not a lock mass; the user who wants the survey scans alone names the preset.
#[test]
fn a_thinned_mse_file_is_dia_and_the_user_can_choose_the_survey_scans() {
    let mse = Waters {
        every: 10,
        energy: Some(30.0),
        reference: false,
        ..FILE
    };
    let (code, out) = auto("thin", mse, "auto");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"acquisition\":\"dia\"") && out.contains("\"preset\":\"dia\""),
        "{out}"
    );
    let (code, out) = auto("thin-hrms", mse, "hrms");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"preset\":\"hrms\"") && out.contains("MS1 only"),
        "{out}"
    );
}

/// Six functions (WATERS-MZML-FUNCTIONS): the item names the mix and the lock mass, and every MS1 function is a channel.
#[test]
fn six_functions_are_told_apart_by_file_info_and_file_channels() {
    let dir = std::env::temp_dir().join(format!("mzlab-waters-{}-six", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s.mzML");
    let six = Waters {
        surveys: 240,
        declared: true,
        ..FILE
    };
    std::fs::write(&file, six.six_functions()).unwrap();
    let run = |args: &[&str]| {
        let o = crate::contract_tests::run(&[args, &[&*file.to_string_lossy(), "--json"]].concat());
        (o.code, String::from_utf8(o.stdout).unwrap())
    };
    let (code, info) = run(&["file", "info"]);
    let (_, channels) = run(&["file", "channels"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(code, 0, "{info}");
    assert!(
        info.contains("MS (functions 1, 3, 4, 5)") && info.contains("Lock mass"),
        "{info}"
    );
    for n in [1, 3, 4, 5, 6] {
        assert!(
            channels.contains(&format!("\"ms:function {n} MS\"")),
            "{n}: {channels}"
        );
    }
    assert!(!channels.contains("ms:function 2"), "{channels}");
}
