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

#[test]
fn an_output_that_cannot_be_written_keeps_path_and_cause_apart() {
    let to = std::path::PathBuf::from("/no-such-folder-of-mzlab/x.json");
    let o = crate::emit("x", &Some(to.clone()));
    assert_eq!(o.code, 6);
    let e = o.error.unwrap();
    assert_eq!(e.params[0], ("path".to_string(), to.display().to_string()));
    assert_eq!(e.params[1].0, "detail");
    assert!(
        o.stderr
            .starts_with("error: The output /no-such-folder-of-mzlab/x.json cannot be written."),
        "{}",
        o.stderr
    );
}

#[test]
fn a_conversion_that_wrote_nothing_says_the_sentence_and_not_the_key() {
    let d = std::env::temp_dir().join(format!("mzlab_convert_text_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("photo.jpg");
    std::fs::write(&f, b"not a run").unwrap();
    for extra in [&[][..], &["--dry-run"][..]] {
        let out = d.join("out");
        let mut a = vec![
            "file",
            "convert",
            f.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ];
        a.extend(extra);
        let o = run(&a);
        assert_eq!(o.code, 1, "{}", o.stderr);
        assert!(
            o.stderr.contains("photo.jpg: File type not accepted"),
            "{}",
            o.stderr
        );
        assert!(!o.stderr.contains("name=photo.jpg"), "{}", o.stderr);
        assert!(
            !o.stderr.contains("the other files are written"),
            "{}",
            o.stderr
        );
    }
    let _ = std::fs::remove_dir_all(d);
}

/// An MRM file of the examples: chromatograms only, nothing for the commands that need spectra.
fn mrm() -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mzlab/web/esempi/");
    format!("{root}MRM-Sample-0min.mzML")
}

#[test]
fn a_file_without_spectra_is_said_and_not_left_as_an_empty_answer() {
    let o = run(&["features", &mrm()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(String::from_utf8(o.stdout).unwrap().lines().count(), 1);
    assert!(o.stderr.contains("no feature was found"), "{}", o.stderr);

    let o = run(&["estimate", &mrm()]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr.starts_with("error: nothing could be measured"),
        "{}",
        o.stderr
    );
    let v = doc(&run(&["estimate", &mrm(), "--json"]));
    let said = v.get("message").and_then(Value::str).unwrap();
    assert!(said.starts_with("nothing could be measured"), "{said}");
}
