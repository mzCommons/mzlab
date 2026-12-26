//! Desktop must preserve the output and structured errors of the CLI and WASM encoders.
use mzlab_core::figure_scene::input::{encode_pdf, encode_pptx, encode_svg};
use mzlab_desktop::{rpc::Answer, State};
use serde_json::json;

fn render(state: &State, op: &str, body: &str) -> mzlab_core::Result<Vec<u8>> {
    match state.rpc(op, &json!({"body": body}), &[])? {
        Answer::Bytes(bytes) => Ok(bytes),
        Answer::Text(_) => panic!("{op} must return binary output"),
    }
}

fn scene(label: &str) -> String {
    json!({"dpi": 300, "scene": {
        "width": 640, "height": 320, "background": [255,255,255],
        "primitives": [
            {"Polyline": {"points": [[12.5,280],[12.5,70]], "width": 1, "color": [32,60,120]}},
            {"Label": {"anchor": "middle", "at": [320,50], "text": label, "size": 14, "color": [0,0,0]}}
        ]
    }})
    .to_string()
}

#[test]
fn frozen_spectrum_needs_no_loaded_file() {
    let state = State::new();
    let body = scene("317.1642");
    assert_eq!(
        render(&state, "lr_figure_svg", &body).unwrap(),
        encode_svg(&body).unwrap().bytes
    );
    assert_eq!(
        render(&state, "lr_figure_pptx", &body).unwrap(),
        encode_pptx(&body).unwrap().bytes
    );
    assert_eq!(
        render(&state, "lr_figure_pdf", &body).unwrap(),
        encode_pdf(&body).unwrap().bytes
    );
}

#[test]
fn label_escaping_and_format_specific_failures_survive_rpc() {
    let state = State::new();
    let body = scene("Δ < A & B");
    assert_eq!(
        render(&state, "lr_figure_svg", &body).unwrap(),
        encode_svg(&body).unwrap().bytes
    );
    assert_eq!(
        render(&state, "lr_figure_pptx", &body).unwrap(),
        encode_pptx(&body).unwrap().bytes
    );
    assert_eq!(
        render(&state, "lr_figure_pdf", &body).unwrap_err(),
        encode_pdf(&body).unwrap_err()
    );
    for invalid in ["", "{", r#"{"scene":{},"dpi":0}"#] {
        assert_eq!(
            render(&state, "lr_figure_svg", invalid).unwrap_err(),
            encode_svg(invalid).unwrap_err()
        );
        assert_eq!(
            render(&state, "lr_figure_pptx", invalid).unwrap_err(),
            encode_pptx(invalid).unwrap_err()
        );
        assert_eq!(
            render(&state, "lr_figure_pdf", invalid).unwrap_err(),
            encode_pdf(invalid).unwrap_err()
        );
    }
}
