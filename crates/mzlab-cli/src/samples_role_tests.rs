//! `sample table --role` and `sample pair --role`: the role words of a lab on the command line, their log, their exit codes and the bytes the app and
//! the site give for the same words (`tests/dati/role_words.json`, the `samples` part of the `model` answer).

use mzlab_core::json::{parse, write_value, Out};

fn run(args: &[&str], stdin_names: Option<&std::path::Path>) -> (u8, String, String) {
    let mut a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    if let Some(p) = stdin_names {
        a.extend(["--names".to_string(), p.to_string_lossy().into_owned()]);
    }
    let o = crate::execute(&a);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn names_file(tag: &str, names: &[&str]) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_rolewords_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("names.txt");
    std::fs::write(&p, names.join("\n")).unwrap();
    p
}

#[test]
fn a_unit_that_is_not_converted_is_a_warning_and_no_number() {
    let p = names_file("u", &["std_5pg_mL", "std_10nM", "cal_1_10nM", "std_5"]);
    let (code, out, err) = run(&["sample", "table"], Some(&p));
    assert_eq!(code, 0, "{err}");
    let doc = parse(out.as_bytes()).unwrap();
    let rows: Vec<_> = doc.get("samples").unwrap().arr().iter().collect();
    let conc = |i: usize| rows[i].get("concentration").and_then(|c| c.f64());
    let unit = |i: usize| rows[i].get("concentration_unit").and_then(|c| c.str());
    assert_eq!((conc(0), unit(0)), (Some(5.0), Some("pgml")));
    assert_eq!((conc(1), conc(2), conc(3)), (None, None, Some(5.0)));
    let warned: Vec<&str> = err.lines().filter(|l| l.starts_with("warning: ")).collect();
    assert!(
        warned.len() == 2 && warned[0].contains("std_10nM: ") && warned[1].contains("cal_1_10nM: "),
        "{err}"
    );
}

#[test]
fn the_table_takes_the_words_and_logs_them_as_role_word() {
    let p = names_file("t", &["Smp_dc_t30min", "Smp_t30min", "Smp_REF"]);
    let (code, out, err) = run(
        &[
            "sample",
            "table",
            "--role",
            "dark=dc",
            "--role=std=ref",
            "--text",
        ],
        Some(&p),
    );
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("Smp_dc_t30min\tdark\t30\t") && out.contains("Smp_REF\tstd\t-\t"),
        "{out}"
    );
    assert!(
        err.contains("auto: Smp_dc_t30min kind=dark \"dc\" rule=role-word"),
        "{err}"
    );
    assert!(
        err.contains("auto: Smp_REF kind=std \"REF\" rule=role-word"),
        "{err}"
    );
    // without --role the same names keep the built-in roles
    let (_, plain, plain_err) = run(&["sample", "table", "--text"], Some(&p));
    assert!(plain.contains("Smp_dc_t30min\tsample\t30\t"), "{plain}");
    // the short mark is listed as evidence only when no word read it
    assert!(!err.contains("short:"), "{err}");
    assert!(
        plain_err.contains("short: Smp_dc_t30min \"dc\" at 4-6 could be dark (role kept: sample)"),
        "{plain_err}"
    );
}

#[test]
fn a_bad_role_or_word_or_a_missing_value_is_exit_2() {
    let p = names_file("b", &["Smp_dc"]);
    for (args, key) in [
        (
            &["sample", "table", "--role", "darkish=dc"][..],
            "error.badRole",
        ),
        (
            &["sample", "table", "--role", "dark=d-c"][..],
            "error.badRoleWord",
        ),
        (&["sample", "table", "--role"][..], "--role needs ROLE"),
        (
            &["sample", "pair", "s.json", "x.mzML", "--role", "nope=x"][..],
            "error.badRole",
        ),
    ] {
        let names = (args[1] == "table" && args.len() > 3).then_some(p.as_path());
        let (code, out, err) = run(args, names);
        assert_eq!(code, 2, "{args:?} {err}");
        assert!(out.is_empty() || out.contains("\"error/1\""), "{out}");
        assert!(err.contains(key), "{args:?} {err}");
    }
}

#[test]
fn the_table_is_the_samples_of_the_app_and_site_answer() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/dati/role_words.json"
    ))
    .unwrap();
    let fx = parse(text.as_bytes()).unwrap();
    for c in fx
        .get("cases")
        .unwrap()
        .arr()
        .iter()
        .filter(|c| c.get("model").is_none())
    {
        let names: Vec<&str> = c
            .get("names")
            .unwrap()
            .arr()
            .iter()
            .filter_map(|n| n.str())
            .collect();
        let p = names_file("f", &names);
        let mut args = vec!["sample", "table"];
        for r in c.get("roles").unwrap().arr() {
            args.extend(["--role", r.str().unwrap()]);
        }
        let (code, out, _) = run(&args, Some(&p));
        assert_eq!(code, 0);
        let answer = parse(c.get("answer").unwrap().str().unwrap().as_bytes()).unwrap();
        let mut o = Out::default();
        write_value(&mut o, answer.get("samples").unwrap());
        assert_eq!(out, o.0 + "\n");
    }
}

#[test]
fn the_pair_proposes_a_missing_file_from_the_word() {
    let d = std::env::temp_dir().join(format!("mzlab_rolewords_p_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let s = d.join("samples.json");
    let files = vec![("A_t30min".to_string(), String::new(), String::new())];
    std::fs::write(
        &s,
        mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)),
    )
    .unwrap();
    let s = s.to_string_lossy().into_owned();
    let (code, out, _) = run(
        &[
            "sample",
            "pair",
            &s,
            "A_t30min",
            "B_dk_t30min",
            "--role",
            "dark=dk",
            "--json",
        ],
        None,
    );
    assert_eq!(code, 1);
    let v = parse(out.as_bytes()).unwrap();
    let note = &v.get("pairing").unwrap().arr()[0];
    let get = |k: &str| note.get(k).and_then(|x| x.str()).unwrap_or("").to_string();
    assert_eq!(
        (get("action"), get("role"), get("evidence")),
        ("proposed".into(), "dark".into(), "dk".into())
    );
}
