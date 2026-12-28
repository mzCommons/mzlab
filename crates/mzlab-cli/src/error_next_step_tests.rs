//! Errors that name the real cause in `params` and the next call in `hint` (one test per audited case): an unknown channel, a sibling flag, a suspect list,
//! a failure that is not an index, a template input, a path that cannot be read.

use mzlab_core::json::{parse, Value};

use crate::execute;

fn run(args: &[&str]) -> crate::Outcome {
    execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn doc(o: &crate::Outcome) -> Value {
    parse(&o.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stdout)))
}

fn param(v: &Value, k: &str) -> String {
    v.get("params")
        .and_then(|p| p.get(k))
        .and_then(Value::str)
        .unwrap_or_default()
        .to_string()
}

fn mzml() -> String {
    format!(
        "{}/../../tests/data/groups/N2_t10_r1.mzML",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn an_unknown_channel_names_the_ids_of_the_file_and_the_command_that_lists_them() {
    let o = run(&["trace", "chrom", &mzml(), "--id", "99", "--json"]);
    assert_eq!(o.code, 5, "{}", o.stderr);
    let v = doc(&o);
    assert_eq!(
        v.get("error_key").and_then(Value::str),
        Some("err.channel.unknown")
    );
    assert_eq!(param(&v, "id"), "99");
    assert!(param(&v, "count").parse::<usize>().unwrap() > 0);
    assert!(param(&v, "known").contains("tic"), "{}", param(&v, "known"));
    let hint = v.get("hint").and_then(Value::str).unwrap();
    assert!(hint.contains("mzlab-cli file channels"), "{hint}");
}

#[test]
fn a_flag_of_a_sibling_command_names_the_right_one() {
    let o = run(&["trace", "chrom", &mzml(), "--channel", "tic", "--json"]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    let v = doc(&o);
    assert!(
        param(&v, "message").contains("--id"),
        "{}",
        param(&v, "message")
    );
}

#[test]
fn a_suspect_list_without_a_key_column_names_what_is_missing() {
    let e = mzlab_core::Error::new("err.flow.screen.csv")
        .with("file", "suspects.csv")
        .with("missing", "InChIKey or SMILES");
    let o = crate::Outcome::fail_error(&e);
    assert!(o.stderr.contains("InChIKey or SMILES"), "{}", o.stderr);
    assert!(!o.error.as_ref().unwrap().hint.is_empty());
}

#[test]
fn an_answer_the_command_cannot_split_is_not_an_index_error() {
    let o = crate::Outcome::fail_error(&crate::error_text::answer_error("/api/specpeak"));
    let f = o.error.as_ref().unwrap();
    assert_eq!(f.key, "err.cli.answer");
    assert!(
        o.stderr.starts_with("error: The engine answer of /api/specpeak has a shape this command does not read. (err.cli.answer)"),
        "{}",
        o.stderr
    );
    assert!(f
        .params
        .iter()
        .any(|(k, v)| k == "route" && v == "/api/specpeak"));
    assert!(!f.hint.is_empty());
    let idx = crate::Outcome::fail_error(&mzlab_core::Error::new("error.badIndex"));
    assert!(!idx.error.as_ref().unwrap().hint.is_empty());
}

#[test]
fn a_template_names_each_input_with_its_real_format_and_type() {
    let o = run(&["flow", "steps", "--id", "tp.generate", "--template"]);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(t.contains("\"parent.txt\""), "{t}");
    assert!(
        t.contains("\"type\":\"structure\"") || t.contains("\"dataType\":\"structure\""),
        "{t}"
    );
    let o = run(&["flow", "steps", "--id", "report.methods", "--template"]);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(t.contains("\"run.json\""), "{t}");
}

#[test]
fn an_unreadable_path_is_the_path_alone_with_the_system_text_in_detail() {
    let o = run(&["mol", "open", "/no/such/dir/x.cdxml", "--json"]);
    assert_eq!(o.code, 4, "{}", o.stderr);
    let v = doc(&o);
    assert_eq!(
        v.get("error_key").and_then(Value::str),
        Some("err.cli.file")
    );
    assert_eq!(param(&v, "path"), "/no/such/dir/x.cdxml");
    assert!(
        param(&v, "detail").contains("No such file"),
        "{}",
        param(&v, "detail")
    );
    assert!(!v.get("hint").and_then(Value::str).unwrap().is_empty());
}

/// A file that is not a `.wiff` is named by its own name (never `?`), the hint of a damaged index names `--cache`, and `file index` without a folder says which flag it needs.
#[test]
fn messages_name_the_file_and_the_cache_flag() {
    let d = std::env::temp_dir().join(format!("mzlab_cli_msgs_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("plain.mzML");
    std::fs::write(&f, b"<mzML/>").unwrap();
    let f = f.display().to_string();
    for args in [
        ["file", "inventory", f.as_str()],
        ["file", "verify", f.as_str()],
    ] {
        let mut a = args.to_vec();
        if args[1] == "verify" {
            a.extend(["--against", f.as_str()]);
        }
        let o = run(&a);
        assert_eq!(o.code, 4, "{a:?}: {}", o.stderr);
        assert!(
            o.stderr.contains("plain.mzML is not a valid .wiff file"),
            "{}",
            o.stderr
        );
        assert!(!o.stderr.contains("? is not"), "{}", o.stderr);
    }
    let idx = crate::Outcome::fail_error(&mzlab_core::Error::new("error.badIndex"));
    assert!(idx.error.as_ref().unwrap().hint.contains("--cache DIR"));
    let o = run(&["commands", "--find", "pre-build the index cache", "--json"]);
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains("file index FILE..."));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_layout_not_read_yet_points_to_the_file_offer_form() {
    let h = super::default_hint("err.file.rawVersion");
    assert!(h.contains("template=file-offer.yml"), "{h}");
    assert!(h.contains("under CC0"), "{h}");
    assert!(!super::default_hint("err.cli.file").contains("file-offer"));
}

#[test]
fn a_zip_is_answered_with_the_command_that_opens_it() {
    let d = tempfile::tempdir().unwrap();
    let zip = d.path().join("RUN.ZIP");
    std::fs::write(&zip, b"PK\x03\x04 invented").unwrap();
    let (z, out) = (
        zip.display().to_string(),
        d.path().join("o").display().to_string(),
    );
    for a in [
        &["file", "info", &z, "--json"][..],
        &["file", "items", &z, "--json"],
        &["file", "convert", &z, "--out", &out, "--json"],
    ] {
        let o = run(a);
        assert_eq!(o.code, 4, "{a:?}: {}", o.stderr);
        let v = doc(&o);
        assert_eq!(
            v.get("error_key").and_then(Value::str),
            Some("err.file.notAccepted"),
            "{a:?}"
        );
        let hint = v.get("hint").and_then(Value::str).unwrap();
        assert!(hint.contains("mzlab-cli file unzip"), "{a:?}: {hint}");
    }
}

#[test]
fn a_zip_under_the_name_of_a_run_is_told_as_a_zip_not_as_a_damaged_file() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o").display().to_string();
    for name in ["S1.raw", "S1.D", "S1.wiff"] {
        let p = d.path().join(name);
        std::fs::write(&p, b"PK\x03\x04 invented").unwrap();
        let z = p.display().to_string();
        for a in [
            &["file", "info", &z, "--json"][..],
            &["file", "convert", &z, "--out", &out, "--json"],
        ] {
            let o = run(a);
            assert_eq!(o.code, 4, "{a:?}: {}", o.stderr);
            let v = doc(&o);
            let text = |k| v.get(k).and_then(Value::str).unwrap();
            assert_eq!(text("error_key"), "err.file.renamed", "{a:?}");
            assert!(text("hint").contains("mzlab-cli file unzip"), "{a:?}");
        }
    }
}

#[test]
fn an_option_where_a_subcommand_goes_names_the_subcommands() {
    let o = run(&["trace", "--json"]);
    assert_eq!(o.code, 2);
    let v = doc(&o);
    assert_eq!(
        param(&v, "message"),
        "trace needs a subcommand before --json"
    );
    let hint = v.get("hint").and_then(Value::str).unwrap();
    assert!(hint.contains("trace xic"), "{hint}");
    let o = run(&["--json"]);
    assert_eq!(o.code, 2);
    assert_eq!(param(&doc(&o), "message"), "no command before --json");
}

#[test]
fn a_photo_is_not_asked_for_as_a_file_to_publish() {
    let hint = |name: &str| {
        let e = mzlab_core::Error::new("err.file.notAccepted").with("name", name);
        crate::Outcome::fail_error(&e).error.unwrap().hint
    };
    assert_eq!(hint("photo.JPG"), "");
    assert_eq!(hint("list.xlsx"), "");
    assert!(hint("run.xyz").contains("file-offer"));
    assert!(hint("noextension").contains("file-offer"));
}
