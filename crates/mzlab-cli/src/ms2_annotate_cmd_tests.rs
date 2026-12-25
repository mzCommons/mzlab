//! `ms2 annotate` as the user calls it: the document of the engine, the exits and the refusals.
use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_command_prints_the_engine_document_and_exits_are_pinned() {
    let d = std::env::temp_dir().join(format!("ms2annot-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let spec = d.join("s.txt");
    std::fs::write(
        &spec,
        "# invented peaks\n166.0863 100\n120.0808\t900\n91.5,5\n",
    )
    .unwrap();
    let s = spec.to_str().unwrap();
    let o = run(&[
        "ms2",
        "annotate",
        "C9H11NO2",
        "--spectrum",
        s,
        "--ref",
        "index=1",
        "--sn",
        "0.2",
    ]);
    assert_eq!(o.code, 0);
    // the refusal names the option
    let bad = run(&[
        "ms2",
        "annotate",
        "C9H11NO2",
        "--spectrum",
        s,
        "--sn",
        "nan",
    ]);
    assert_eq!(bad.code, 2);
    assert!(bad.stderr.contains("--sn needs a number"), "{}", bad.stderr);
    let want = mzlab_core::composition::annot_route::route(
        r#"{"formula":"C9H11NO2","peaks":[[166.0863,100],[120.0808,900],[91.5,5]],"ref":{"index":1},"sn":0.2}"#,
    )
    .unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    assert_eq!(run(&["ms2", "annotate", "--help"]).code, 0);
    for bad in [
        vec!["ms2", "annotate"],
        vec!["ms2", "annotate", "C9H11NO2"],
        vec!["ms2", "annotate", "C9H11NO2", "--spectrum", s, "--nope"],
        vec!["ms2", "annotate", "C9H11NO2", "--spectrum", s, "--ee", "x"],
        vec![
            "ms2",
            "annotate",
            "C9H11NO2",
            "--spectrum",
            s,
            "--ref",
            "index=9",
        ],
        vec!["ms2", "annotate", "Xx9", "--spectrum", s],
    ] {
        assert_eq!(run(&bad).code, 2, "{bad:?}");
    }
    assert_eq!(
        run(&[
            "ms2",
            "annotate",
            "C9H11NO2",
            "--spectrum",
            "/nonexistent/s.txt"
        ])
        .code,
        4
    );
    std::fs::remove_dir_all(&d).ok();
}
