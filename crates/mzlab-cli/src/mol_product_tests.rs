//! Tests of `mzlab-cli mol product` (`mol_product_cmd.rs`): the bytes of the shared fixture, and the exit codes.

use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// Runs the command on a request written to a file.
fn ask(name: &str, req: &str) -> crate::Outcome {
    let p = std::env::temp_dir().join(format!("mol_product_{name}_{}.json", std::process::id()));
    std::fs::write(&p, req).unwrap();
    let o = run(&["mol", "product", p.to_str().unwrap()]);
    std::fs::remove_file(&p).ok();
    o
}

#[test]
fn the_command_gives_the_bytes_of_the_fixture() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/data/tp_structures/cases.json")).unwrap();
    for (i, c) in fx["cases"].as_array().unwrap().iter().enumerate() {
        let o = ask(&i.to_string(), &c["request"].to_string());
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("{}\n", c["answer"].as_str().unwrap()),
            "{}",
            c["about"]
        );
    }
}

#[test]
fn the_exit_code_tells_what_is_wrong() {
    let code = |name: &str, req: &str| ask(name, req).code;
    assert_eq!(code("json", "{"), 4);
    assert_eq!(code("nitrogen", r#"{"smiles":"CCO","change":"-N"}"#), 1);
    assert_eq!(code("none", r#"{"smiles":"CCO","change":"+C9H9"}"#), 0);
    for a in [vec!["mol", "product"], vec!["mol", "product", "a", "b"]] {
        assert_eq!(run(&a).code, crate::exit::usage_or_missing(&a), "{a:?}");
    }
    assert_eq!(run(&["mol", "product", "--help"]).code, 0);
}
