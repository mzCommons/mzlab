//! The role words of a lab in the app: the route `lr_samples` / `model` with a `roles` key (what the page posts to `api/samples/model`) answers the bytes
//! of `tests/dati/role_words.json`, which the lazy `.wasm` `search` and `mzlab-cli sample table --role` are held to as well (tests/test_rolewords_wasm.py);
//! without `roles` the route is `apply_model` as before, and a bad role is `error.badRole`. Synthetic names only.

use mzlab_core::json::{parse, write_value, Out};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

fn app(st: &State, body: &str) -> Result<String, String> {
    match st.rpc("lr_samples", &json!({"cop": "model", "body": body}), &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(_) => Err("not a text".into()),
        Err(e) => Err(format!("{e:?}")),
    }
}

#[test]
fn the_app_answers_the_fixture_byte_for_byte() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/dati/role_words.json"
    ))
    .unwrap();
    let fx = parse(text.as_bytes()).unwrap();
    let st = State::new();
    let cases = fx.get("cases").unwrap().arr();
    assert!(cases.len() >= 2);
    for c in cases {
        // the request as written (the order of the roles is their priority)
        let mut o = Out::default();
        write_value(&mut o, c.get("request").unwrap());
        let want = c.get("answer").and_then(|a| a.str()).unwrap();
        assert_eq!(app(&st, &o.0).unwrap(), want);
        assert_eq!(mzlab_core::samples::model_route(&o.0).unwrap(), want);
    }
}

#[test]
fn without_roles_the_app_answers_the_model_as_before_and_a_bad_role_fails() {
    let st = State::new();
    let body = r#"{"model":"{matrix}_{series}_T{time}","files":[{"name":"MQ_A_T30","sha256":"","kind":""}]}"#;
    assert_eq!(
        app(&st, body).unwrap(),
        mzlab_core::samples::route_all("model", body).unwrap()
    );
    let bad = r#"{"roles":{"darkish":["dc"]},"files":[]}"#;
    assert!(app(&st, bad).unwrap_err().contains("error.badRole"));
}
