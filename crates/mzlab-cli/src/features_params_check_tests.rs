//! `features --params`: a key or a value the run would not use is a usage error (#10545).

use crate::execute;

/// The answer to `features` with `text` as its params file: the file is read before any input.
fn with(name: &str, text: &str) -> (u8, String) {
    let p = std::env::temp_dir().join(format!("mzlab-params-{}-{name}.json", std::process::id()));
    std::fs::write(&p, text).unwrap();
    let a = ["features", "gone.mzML", "--params", p.to_str().unwrap()];
    let o = execute(&a.map(String::from));
    let _ = std::fs::remove_file(&p);
    (o.code, o.stderr)
}

#[test]
fn a_key_or_a_value_that_would_be_dropped_is_refused() {
    let cases = [
        (r#"{"min_heigth": 1000}"#, "unknown key \"min_heigth\""),
        (r#"{"rt_gap": 0.5}"#, "\"step\": \"features.align\""),
        (r#"{"engine": "untargeted"}"#, "unknown key \"engine\""),
        (r#"{"min_height": -5}"#, "a number above 0"),
        (r#"{"ppm": "10"}"#, "a number above 0"),
        (r#"{"min_points": 2.5}"#, "a whole number"),
        (r#"{"polarity": 0}"#, "1, -1 or null"),
        (r#"{"fill": "yes"}"#, "true or false"),
        (r#"{"dedup": "on"}"#, "\"auto\" or \"off\""),
        (r#"{"dedup_overlap": 2}"#, "from 0 to 1"),
        (r#"{"mz_offset": 0.2}"#, "a text"),
        (r#"{"levels": "Fixed"}"#, "\"fixed\""),
        (r#"{"ppm": 5, "ppm": 10}"#, "written twice"),
        (r#"[1]"#, "not a JSON object"),
        (r#"{"floor": 10"#, "not a JSON object"),
        (r#"{"layers": {}}"#, "not a list"),
        (
            r#"{"layers": [{"step": "features.algin"}]}"#,
            "unknown step",
        ),
        (
            r#"{"layers": [{"step": "features.align", "parms": {}}]}"#,
            "unknown key \"parms\"",
        ),
    ];
    for (k, (text, says)) in cases.iter().enumerate() {
        let (code, err) = with(&k.to_string(), text);
        assert_eq!(code, 2, "{text}: {err}");
        assert!(err.contains(says), "{text}: {err}");
    }
}

/// `--centroid` rewrites the file's keys: a file that is not JSON used to be dropped whole.
#[test]
fn a_broken_file_is_not_replaced_by_the_flag() {
    let p = std::env::temp_dir().join(format!("mzlab-params-{}-c.json", std::process::id()));
    std::fs::write(&p, "min_height=5").unwrap();
    let p_text = p.to_str().unwrap();
    let a = [
        "features",
        "gone.mzML",
        "--params",
        p_text,
        "--centroid",
        "on",
    ];
    let o = execute(&a.map(String::from));
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 2, "{}", o.stderr);
}

/// Every key the help and the panel write goes through to the inputs.
#[test]
fn the_keys_of_the_panel_are_taken() {
    let (code, err) = with(
        "all",
        r#"{"polarity": null, "mode": "ion", "preset": "nominal", "floor": 10, "min_height": 100, "min_points": 3,
            "ppm": 5, "rt_tol": 0.1, "fill": false, "centroid": "off", "recenter": "auto", "dedup": "off",
            "dedup_overlap": 0, "mz_offset": "0", "rt_ref": "off", "ms2_spectrum": "best", "ms2_background": true,
            "levels": "fixed",
            "layers": [{"step": "features.align", "params": {"rt_gap": 0.5}}, {"step": "features.detect"}]}"#,
    );
    // the only thing wrong is the input, which is not there
    assert_eq!(code, 4, "{err}");
}
