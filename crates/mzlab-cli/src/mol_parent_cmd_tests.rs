//! `mzlab-cli mol parent`: the bytes of `tests/dati/parent_card.json` (the engine, the app and the molkit `.wasm` are held to the same file), the plain text,
//! the reference MS2 link and the exit codes.
use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/dati/parent_card.json")).unwrap()
}

#[test]
fn every_case_of_the_fixture_is_the_json_of_the_command() {
    let dir = std::env::temp_dir().join(format!("mol_parent_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for c in fixture()["cases"].as_array().unwrap() {
        let mut args: Vec<String> = ["mol", "parent"].map(String::from).into();
        args.extend(
            c["cli"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_string()),
        );
        args.push("--json".into());
        if let Some(name) = c["ms2_name"].as_str() {
            let p = dir.join(name);
            std::fs::write(&p, c["ms2_bytes"].as_str().unwrap()).unwrap();
            args.extend(["--ms2".into(), p.to_str().unwrap().into()]);
        }
        let o = execute(&args);
        assert_eq!(o.code, 0, "{}: {}", c["name"], o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("{}\n", c["parent"].as_str().unwrap()),
            "{}",
            c["name"]
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_plain_form_is_a_card_and_the_choices_go_to_standard_error() {
    let o = run(&["mol", "parent", "smiles:O=C(O)c1ccccc1Cl"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(
        t.contains("C7H5ClO2") && t.contains("[M-H]- 154.9905"),
        "{t}"
    );
    assert!(
        t.contains("logP 2.0382 (prediction") && t.contains("pKa 4.5 carboxylic acid (prediction"),
        "{t}"
    );
    assert!(
        o.stderr
            .contains("choice: adduct = [M+H]+ (default of the steps)"),
        "{}",
        o.stderr
    );
}

#[test]
fn a_labelled_parent_has_its_card() {
    // 13.0033548 + 4 x 1.0078250, by hand
    let o = run(&["mol", "parent", "smiles:[13CH4]"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.contains("M = 17.034655 Da"), "{text}");
}

/// A molecule with no hydrogen cannot lose one, and boron or tin are elements like any other: the card lists what can form.
#[test]
fn a_parent_with_no_hydrogen_or_a_rarer_element_has_its_card() {
    // hexachlorobenzene, butylboronic acid, tetraethyltin
    for (smiles, formula, minus_h) in [
        ("smiles:Clc1c(Cl)c(Cl)c(Cl)c(Cl)c1Cl", "C6Cl6", false),
        ("smiles:CCCC[B](O)O", "C4H11BO2", true),
        ("smiles:CC[Sn](CC)(CC)CC", "C8H20Sn", true),
    ] {
        let o = run(&["mol", "parent", smiles, "--json"]);
        assert_eq!(o.code, 0, "{smiles}: {}", o.stderr);
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["formula"], formula);
        let negative = v["adducts"]["negative"].as_array().unwrap();
        let has = negative.iter().any(|a| a["adduct"] == "[M-H]-");
        assert_eq!(has, minus_h, "{smiles}");
        assert_eq!(v["isotopes"].as_array().unwrap().len(), 2, "{smiles}");
    }
    // asked by hand, an adduct that cannot form is refused
    let hcb = "smiles:Clc1c(Cl)c(Cl)c(Cl)c(Cl)c1Cl";
    let o = run(&["mol", "parent", hcb, "--set", "adduct=[M-H]-"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
}

#[test]
fn out_writes_the_file_and_leaves_standard_output_empty() {
    let p = std::env::temp_dir().join(format!("mol_parent_out_{}.json", std::process::id()));
    let o = run(&[
        "mol",
        "parent",
        "smiles:CCO",
        "--json",
        "--out",
        p.to_str().unwrap(),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    assert_eq!(v["schema"], "parent/1");
    std::fs::remove_file(&p).ok();
}

#[test]
fn errors_have_their_exit_codes_and_a_json_error_under_json() {
    let ms2 = std::env::temp_dir().join(format!("mol_parent_ms2_{}", std::process::id()));
    std::fs::write(&ms2, "x").unwrap();
    let cases: Vec<(Vec<&str>, u8)> = vec![
        (vec!["mol", "parent"], 2),
        (vec!["mol", "parent", "smiles:CCO", "--nope"], 2),
        (vec!["mol", "parent", "smiles:C(("], 2),
        (
            vec!["mol", "parent", "smiles:CCO", "--set", "adduct=[M+X]+"],
            2,
        ),
        (vec!["mol", "parent", "smiles:CCO", "--set", "rt=-1"], 2),
        (
            vec!["mol", "parent", "smiles:CCO", "--set", "colour=red"],
            2,
        ),
        // the file and the scan go together
        (
            vec![
                "mol",
                "parent",
                "smiles:CCO",
                "--ms2",
                ms2.to_str().unwrap(),
            ],
            2,
        ),
        (vec!["mol", "parent", "smiles:CCO", "--scan", "3"], 2),
        (
            vec![
                "mol",
                "parent",
                "smiles:CCO",
                "--ms2",
                "/no/such/ms2.mzML",
                "--scan",
                "3",
            ],
            4,
        ),
        (vec!["mol", "parent", "/no/such/x.mol"], 4),
        (vec!["mol", "parent", "name:caffeine"], 2),
        (vec!["mol", "parent", "smiles:[99Tc]"], 1),
        (
            vec![
                "mol",
                "parent",
                "smiles:CCO",
                "--out",
                "/no/such/dir/x.json",
            ],
            6,
        ),
    ];
    for (a, code) in cases {
        let o = run(&a);
        assert_eq!(o.code, code, "{a:?}: {}", o.stderr);
        assert!(o.stdout.is_empty(), "{a:?}");
        let mut j = a.clone();
        j.push("--json");
        let v: serde_json::Value = serde_json::from_slice(&run(&j).stdout).unwrap_or_default();
        assert_eq!(v["schema"], "error/1", "{j:?}");
    }
    assert_eq!(run(&["mol", "parent", "--help"]).code, 0);
    std::fs::remove_file(&ms2).ok();
}

/// Standard base64 with padding, decoded here and not borrowed from the engine: the fixture bytes are written as the user's file.
fn unb64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes().filter(|&c| c != b'=') {
        acc = acc << 6 | u32::from(val(c));
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

#[test]
fn a_structure_file_is_read_as_the_card_of_the_site_reads_it() {
    // tests/dati/parent_file.json: an SDF of two records (the first is the card, a `records` warning says so) and a UTF-16 molfile (decoded
    // by open/1, a `file:` line on standard error); the same bytes as the two .wasm and the app
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/parent_file.json")).unwrap();
    let dir = std::env::temp_dir().join(format!("mol_parent_file_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let p = dir.join(c["file"].as_str().unwrap());
        std::fs::write(&p, unb64(c["bytes_b64"].as_str().unwrap())).unwrap();
        let o = run(&["mol", "parent", p.to_str().unwrap(), "--json"]);
        assert_eq!(o.code, 0, "{}: {}", c["name"], o.stderr);
        let want = format!("{}\n", c["parent"].as_str().unwrap());
        assert_eq!(String::from_utf8(o.stdout).unwrap(), want, "{}", c["name"]);
        let utf16 = c["name"] == "utf16_molfile";
        assert_eq!(
            o.stderr.contains("file: decoded as UTF-16"),
            utf16,
            "{}",
            c["name"]
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn card_gives_the_bytes_of_the_kept_fixture_and_its_errors_have_codes() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/parent_kept.json")).unwrap();
    let p = std::env::temp_dir().join(format!("mol_parent_card_{}.json", std::process::id()));
    for c in fx["cases"].as_array().unwrap() {
        std::fs::write(&p, c["card"].as_str().unwrap()).unwrap();
        let mut args: Vec<String> = ["mol", "parent", "--card", p.to_str().unwrap()]
            .map(String::from)
            .into();
        args.extend(
            c["cli"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_string()),
        );
        args.push("--json".into());
        let o = execute(&args);
        assert_eq!(o.code, 0, "{}: {}", c["name"], o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("{}\n", c["parent"].as_str().unwrap()),
            "{}",
            c["name"]
        );
    }
    // a missing file 4, a file that is no card 2, a SPEC and a card together 2
    let path = p.to_str().unwrap();
    std::fs::write(&p, "not json").unwrap();
    assert_eq!(run(&["mol", "parent", "--card", path]).code, 2);
    std::fs::remove_file(&p).ok();
    assert_eq!(run(&["mol", "parent", "--card", path]).code, 4);
    assert_eq!(
        run(&["mol", "parent", "smiles:CCO", "--card", path]).code,
        2
    );
}

#[test]
fn sample_needs_a_vendor_ms2_and_a_whole_number() {
    let ms2 = std::env::temp_dir().join(format!("mol_parent_sample_{}.wiff", std::process::id()));
    std::fs::write(&ms2, "x").unwrap();
    let m = ms2.to_str().unwrap();
    // alone, on an mzML or not a whole number it is a usage error; on a vendor file it is kept
    for (a, code) in [
        (vec!["--sample", "2"], 2),
        (
            vec!["--ms2", "/no/ref.mzML", "--scan", "3", "--sample", "2"],
            2,
        ),
        (vec!["--ms2", m, "--scan", "3", "--sample", "x"], 2),
        (
            vec!["--ms2", m, "--scan", "3", "--sample", "2", "--json"],
            0,
        ),
    ] {
        let full: Vec<&str> = ["mol", "parent", "smiles:CCO"]
            .into_iter()
            .chain(a.clone())
            .collect();
        let o = run(&full);
        assert_eq!(o.code, code, "{a:?}: {}", o.stderr);
        if code == 0 {
            let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
            assert_eq!(v["ms2"]["sample"], 2);
        }
    }
    std::fs::remove_file(&ms2).ok();
}

#[test]
fn a_repeat_unit_with_open_ends_says_where_a_polymer_is_searched() {
    let o = run(&["mol", "parent", "*CC(Cl)*"]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(
        o.stderr.contains("err.mol.parent.polymer") && o.stderr.contains("--tp-n"),
        "{}",
        o.stderr
    );
}
