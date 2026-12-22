//! What `spectrum get` writes is what the commands that take a spectrum read; a wrong text is told in a few words.

use super::{of_json, peaks};

fn run(a: &[&str]) -> crate::Outcome {
    crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

const LINES: &str = "# invented peaks\n166.0863 100\n120.0808\t900\n91.5,5\n";
const DOC: &str =
    r#"{"schema":"spectrum/1","x_unit":"m/z","points":[[166.0863,100],[120.0808,900],[91.5,5]]}"#;
const CSV: &str = "mz,intensity\n166.0863,100\n120.0808,900\n91.5,5\n";

fn stdout(o: crate::Outcome) -> String {
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn a_spectrum_document_a_csv_and_plain_lines_give_the_same_answer() {
    let d = tempfile::tempdir().unwrap();
    let file = |name: &str, t: &str| {
        let p = d.path().join(name);
        std::fs::write(&p, t).unwrap();
        p.display().to_string()
    };
    let (txt, json, csv) = (
        file("s.txt", LINES),
        file("s.json", DOC),
        file("s.csv", CSV),
    );
    for cmd in [
        &["ms2", "annotate", "C9H11NO2", "--spectrum"][..],
        &["ms2", "checks", "166.0863", "--ms1"],
        &["ion", "formula", "166.0863", "--spectrum"],
    ] {
        let ask = |f: &str| stdout(run(&[cmd, &[f]].concat()));
        let want = ask(&txt);
        assert_eq!(ask(&json), want, "{cmd:?}");
        assert_eq!(ask(&csv), want, "{cmd:?}");
    }
    // the search box reads its own form and the document of `spectrum get`
    let own = file(
        "own.json",
        r#"{"mz":[166.0863,120.0808,91.5],"y":[100,900,5]}"#,
    );
    let ask = |f: &str| stdout(run(&["search", "120.0808", "--spectrum", f]));
    assert_eq!(ask(&json), ask(&own));
}

#[test]
fn a_text_that_is_no_spectrum_is_a_short_usage_error() {
    let d = tempfile::tempdir().unwrap();
    let long = format!("{{\"schema\":\"other/1\",\"x\":\"{}\"}}", "a".repeat(5000));
    for (name, text) in [
        ("other.json", long.as_str()),
        ("cut.json", r#"{"points":[[1,2]"#),
        ("uv.json", r#"{"x_unit":"nm","points":[[254,2]]}"#),
        ("words.txt", &"no peaks here ".repeat(400)),
    ] {
        let p = d.path().join(name);
        std::fs::write(&p, text).unwrap();
        let p = p.display().to_string();
        for cmd in [
            &["ms2", "annotate", "C9H11NO2", "--spectrum"][..],
            &["ms2", "checks", "166.0863", "--ms1"],
            &["ion", "formula", "166.0863", "--spectrum"],
        ] {
            let o = run(&[cmd, &[p.as_str()]].concat());
            assert_eq!(o.code, 2, "{cmd:?} {name}: {}", o.stderr);
            assert!(o.stderr.len() < 400, "{cmd:?} {name}: {}", o.stderr.len());
        }
    }
}

#[test]
fn the_pairs_are_read_from_both_shapes_of_a_document() {
    let two = vec![(100.5, 7.0), (200.25, 8.0)];
    assert_eq!(peaks(r#"{"mz":[100.5,200.25],"y":[7,8]}"#).ok(), Some(two));
    assert!(peaks(r#"{"mz":[100.5,200.25],"y":[7]}"#).is_err());
    assert!(of_json("100.5 7").is_none());
    assert_eq!(peaks("").ok(), Some(Vec::new()));
}
