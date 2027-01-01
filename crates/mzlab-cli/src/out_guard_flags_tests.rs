//! The flags of a line read once, before the command (`out_guard_flags.rs`), and the messages a first call meets.

use crate::{execute, Outcome};

fn run(a: &[&str]) -> Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn usage(a: &[&str], says: &[&str]) {
    let o = run(a);
    assert_eq!(o.code, 2, "{a:?}: {}", o.stderr);
    for s in says {
        assert!(o.stderr.contains(s), "{a:?}: {}", o.stderr);
    }
}

#[test]
fn a_flag_that_takes_one_value_is_refused_when_given_twice() {
    usage(
        &["trace", "xic", "x.mzML", "--mz", "200", "--mz", "300"],
        &["--mz is given twice", "--mz A,B"],
    );
    usage(
        &["raw", "xic", "x.raw", "--mz", "200", "--mz", "300"],
        &["--mz is given twice"],
    );
    // the value of a flag is never taken for a flag
    let o = run(&["search", "--table", "--table"]);
    assert!(!o.stderr.contains("given twice"), "{}", o.stderr);
}

/// Every flag the catalog calls repeatable, and every NAME=VALUE one, still goes through as many times as it is written.
#[test]
fn a_repeatable_flag_passes_twice_in_every_command() {
    let mut seen = 0;
    for e in crate::cmd::entries() {
        for f in crate::catalog::full::flags(e, &crate::catalog::usage_of(e)) {
            let line: Vec<String> = [&f.name, "a=1", &f.name, "b=2"].map(String::from).to_vec();
            let refused = super::check(e, &line).is_err();
            let one = !f.repeat && !matches!(f.kind, "bool" | "set");
            assert_eq!(refused, one, "{} {}", e.name, f.name);
            seen += usize::from(!one);
        }
    }
    assert!(seen > 50, "{seen}");
}

/// A flag that only the command's own help names (#10540).
#[test]
fn a_flag_of_the_detailed_help_alone_is_refused_twice_too() {
    for (a, b) in [("pos", "neg"), ("neg", "pos")] {
        usage(
            &["flow", "auto", "x.mzML", "--polarity", a, "--polarity", b],
            &["--polarity is given twice"],
        );
    }
    let o = run(&["flow", "auto", "x.mzML", "--polarity", "pos"]);
    assert!(!o.stderr.contains("given twice"), "{}", o.stderr);
    let o = run(&["flow", "auto", "x.mzML", "--lib", "a", "--lib", "b"]);
    assert!(!o.stderr.contains("given twice"), "{}", o.stderr);
}

/// The global flags are taken before the command: twice is refused like any other.
#[test]
fn a_global_flag_given_twice_is_refused() {
    for (flag, value) in [
        ("--cache", "a"),
        ("--max-runtime", "90s"),
        ("--lock-mass", "off"),
    ] {
        usage(
            &["schema", "error/1", flag, value, flag, value],
            &[&format!("{flag} is given twice")],
        );
    }
}

#[test]
fn an_equals_sign_is_answered_with_the_form_that_works() {
    usage(
        &["trace", "xic", "x.mzML", "--mz=200"],
        &["unknown option --mz=200", "--mz 200"],
    );
}

#[test]
fn the_time_limit_goes_before_the_command_too() {
    let after = run(&["schema", "error/1", "--max-runtime", "90s"]);
    let before = run(&["--max-runtime", "90s", "schema", "error/1"]);
    assert_eq!(after.code, 0, "{}", after.stderr);
    assert_eq!(before.stdout, after.stdout);
}

#[test]
fn a_message_shows_characters_and_not_their_escapes() {
    let o = run(&["raw", "ms2", "foo", "x.raw"]);
    assert!(o.stderr.contains("“foo”"), "{}", o.stderr);
    let o = run(&["estimate", "--axis", "xx"]);
    assert!(!o.stderr.contains("\\u"), "{}", o.stderr);
}

/// A file that is there but cannot be read as text is not "not found".
#[test]
fn a_binary_table_is_not_reported_as_missing() {
    let p = std::env::temp_dir().join(format!("out_guard_flags_{}.csv", std::process::id()));
    std::fs::write(&p, [b'M', 0xff, 0xfe, 0]).unwrap();
    let f = p.to_str().unwrap();
    let o = run(&["quant", "carryover", f, "--samples", f]);
    std::fs::remove_file(&p).ok();
    assert_eq!(o.code, 4, "{}", o.stderr);
    assert!(o.stderr.contains("err.cli.file"), "{}", o.stderr);
    let o = run(&["quant", "carryover", f, "--samples", f]);
    assert!(o.stderr.contains("fileNotFound"), "{}", o.stderr);
}

#[test]
fn a_csv_given_as_the_feature_table_is_told_what_to_give() {
    let p = std::env::temp_dir().join(format!("out_guard_flags_t_{}.csv", std::process::id()));
    std::fs::write(&p, "id,mz\n1,200.1\n").unwrap();
    let o = run(&["table", "row", p.to_str().unwrap(), "--id", "1"]);
    std::fs::remove_file(&p).ok();
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("flow tables RUNDIR"), "{}", o.stderr);
}

#[test]
fn an_msn_option_without_its_value_is_refused() {
    for a in [
        &["msn", "graph", "x.mzML", "--formula"][..],
        &["msn", "graph", "x.mzML", "--summary", "--truth"],
        &["msn", "graph", "x.mzML", "--smiles", "--summary"],
        &["msn", "rules", "x.txt", "--smiles"],
        &["msn", "rules", "x.txt", "--list"],
        &["msn", "rules", "x.txt", "--activation"],
    ] {
        usage(a, &["needs a value"]);
    }
}

#[test]
fn a_graph_that_is_not_json_is_a_bad_graph_and_not_a_damaged_index() {
    let e = crate::msn_graph_compare::compare("no json", "{}").unwrap_err();
    assert_eq!(e.key, "err.msngrafo.badGraph");
}
