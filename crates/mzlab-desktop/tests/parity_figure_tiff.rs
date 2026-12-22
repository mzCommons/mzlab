//! The desktop takes the same top-down RGBA8 pixels as the CLI and WASM.
use mzlab_core::figure_tiff::Layout;
use mzlab_desktop::{handle_body, State};
use serde_json::json;

#[test]
fn desktop_matches_the_encoder_including_transparency_and_partial_strips() {
    let state = State::new();
    for (width, height, dpi, alpha) in [
        (1, 1, 72, 0),
        (3, 65, 300, 0),
        (1025, 130, 600, 0),
        (1025, 130, 600, 255),
    ] {
        let layout = Layout::new(width, height, dpi).unwrap();
        let pixels: Vec<_> = [31, 82, 99, alpha, 144, 34, 88, 127 | alpha, 1, 2, 3, 255]
            .into_iter()
            .cycle()
            .take(layout.pixel_bytes())
            .collect();
        let layout = layout.for_pixels(&pixels).unwrap();
        let mut expected = Vec::new();
        layout.write(&pixels, &mut expected).unwrap();
        let q = format!("width={width}&height={height}&dpi={dpi}");
        let response = handle_body(&state, "/figure/tiff", &q, &pixels);
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "application/octet-stream");
        assert_eq!(response.body, expected);
    }
}

#[test]
fn reject_invalid_layouts_and_wrong_pixel_counts_before_allocating_output() {
    let state = State::new();
    for (query, len, reason) in [
        ("width=1&height=1&dpi=0", 4, "resolution"),
        ("width=1&height=1", 4, "resolution"),
        ("width=1.5&height=1&dpi=300", 4, "dimensions"),
        ("width=4294967297&height=1&dpi=300", 4, "dimensions"),
        ("width=4097&height=4096&dpi=300", 0, "dimensions"),
        ("width=65537&height=1&dpi=300", 0, "strip_limit"),
        ("width=4096&height=4096&dpi=300", 0, "pixel_length"),
        ("width=1&height=1&dpi=300", 3, "pixel_length"),
        ("width=1&height=1&dpi=300", 5, "pixel_length"),
    ] {
        let response = handle_body(&state, "/figure/tiff", query, &[0; 5][..len]);
        assert_eq!(response.status, 400, "{query}");
        assert_eq!(response.content_type, "application/json");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&response.body).unwrap(),
            json!({"error_key":"err.export.invalid","params":{"reason": reason}}),
            "{query}"
        );
    }
}
