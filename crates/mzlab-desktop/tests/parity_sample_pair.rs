//! The pairing check of `mzlab-cli sample pair --json` in the app: the route `lr_samples` / `pair` (what the Flow sample grid posts to
//! `api/samples/pair`) answers the bytes of `tests/dati/sample_pair.json`, which the lazy `.wasm` `search` and the CLI are held to as well
//! (tests/test_sample_pair_wasm.py). Synthetic names only.

use mzlab_core::json::{parse, write_value, Out};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

fn app(st: &State, body: &str) -> Result<String, String> {
    match st.rpc("lr_samples", &json!({"cop": "pair", "body": body}), &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(_) => Err("not a text".into()),
        Err(e) => Err(format!("{e:?}")),
    }
}

#[test]
fn the_app_answers_the_fixture_byte_for_byte() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/dati/sample_pair.json"
    ))
    .unwrap();
    let fx = parse(text.as_bytes()).unwrap();
    let st = State::new();
    let cases = fx.get("cases").unwrap().arr();
    assert!(cases.len() >= 3);
    for c in cases {
        let mut o = Out::default();
        write_value(&mut o, c.get("request").unwrap());
        let want = c.get("answer").and_then(|a| a.str()).unwrap();
        assert_eq!(app(&st, &o.0).unwrap(), want);
    }
}

#[test]
fn a_request_without_samples_fails_with_its_key() {
    let st = State::new();
    assert!(app(&st, r#"{"files":["a.mzML"]}"#)
        .unwrap_err()
        .contains("error.badSamples"));
}
