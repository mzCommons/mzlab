//! The PNG of an ion image: its shape, holes, colours and text.
use super::*;

#[test]
fn physical_steps_change_only_millimetre_aspect() {
    let mut v = serde_json::json!({"unit":"mm","x":{"n":4,"step":1},"y":{"n":2,"step":4}});
    let mm = Grid::read(&v).unwrap();
    assert_eq!((mm.width, mm.height), (256, 512));
    v["unit"] = "px".into();
    let px = Grid::read(&v).unwrap();
    assert_eq!((px.width, px.height), (512, 256));
    // a pixel twice as tall as it is wide, every second one along x
    let v = serde_json::json!({"unit":"px","pixel":{"x":50,"y":100},"x":{"n":4,"step":2},"y":{"n":2,"step":1}});
    let sized = Grid::read(&v).unwrap();
    assert_eq!((sized.width, sized.height), (512, 256));
}

#[test]
fn png_keeps_holes_zero_and_row_order() {
    use std::io::Read;
    // Little-endian float32: NaN, 0, 1, 2.
    let bytes =
        render(r#"{"unit":"px","x":{"n":2},"y":{"n":2},"data":"AADAfwAAAAAAAIA/AAAAQA=="}"#)
            .unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let at = bytes.windows(4).position(|w| w == b"IDAT").unwrap();
    let len = u32::from_be_bytes(bytes[at - 4..at].try_into().unwrap()) as usize;
    let mut rows = vec![];
    flate2::read::ZlibDecoder::new(&bytes[at + 4..at + 4 + len])
        .read_to_end(&mut rows)
        .unwrap();
    let pixel = |x: usize, y: usize| {
        let p = y * (1 + 4 * (512 + GUTTER)) + 1 + 4 * x;
        &rows[p..p + 4]
    };
    assert_eq!(pixel(0, 0)[3], 0);
    assert_eq!(pixel(256, 0), [68, 2, 85, 255]);
    assert_eq!(pixel(256, 256), [253, 231, 37, 255]);
    assert_eq!(pixel(520, 8), pixel(256, 256));
    assert_eq!(pixel(520, 187), pixel(256, 0));
    assert_eq!(pixel(538, 8), [27, 35, 47, 255]);
}

#[test]
fn the_text_of_the_png_says_what_it_shows() {
    let png = render(r#"{"mz":200.1,"norm":"tic","unit":"px","transition":{"name":"\u00b5"},"x":{"n":1},"y":{"n":1},"data":"AACAPw==","raw":"AACAPw=="}"#).unwrap();
    let text = String::from_utf8_lossy(&png);
    let at = text.find("Description\0").unwrap();
    let json = &text[at + 12..at + 12 + text[at..].find("}}").unwrap_or(0)];
    assert!(
        json.contains("\"mz\":200.1") && json.contains("\\u00b5"),
        "{json}"
    );
    assert!(!text.contains("AACAPw"), "{json}");
    assert!(text.contains(&format!("Software\0mzLab {}", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn scale_samples_only_positive_values_and_clips_outliers() {
    assert_eq!(reference(&[0., f32::NAN]), 1.);
    let mut values = vec![3.; 1000];
    values.extend([0., f32::NAN, 100.]);
    assert_eq!(reference(&values), 3.);
    let long: Vec<_> = (1..=20000).map(|x| x as f32).collect();
    assert_eq!(reference(&long), 19901.);
    assert_eq!(index(100., 3.), 255);
    assert_eq!(index(1.5, 3.), 128);
}
