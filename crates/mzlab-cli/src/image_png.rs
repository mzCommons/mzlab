//! Render the engine's ion-image/1 raster with the site's viridis scale.
//! A fixed legend and bitmap numbers keep output independent of installed fonts.

use flate2::{write::ZlibEncoder, Compression};
use std::io::Write;

type Pixel = [u8; 4];
const GUTTER: usize = 144;
const LIMIT: usize = 2500; // mzlab_core::ion_image::SIDE

// grafici.js: lutSeq("viridis"). Entry zero is reserved for unacquired cells.
fn palette() -> [Pixel; 256] {
    let stops = [
        [68, 1, 84],
        [70, 50, 126],
        [54, 92, 141],
        [39, 127, 142],
        [31, 161, 135],
        [74, 194, 109],
        [159, 218, 58],
        [253, 231, 37],
    ];
    std::array::from_fn(|i| {
        let k = (7 * i / 255).min(6);
        let f = (7 * i - 255 * k) as f64 / 255.;
        let mut p = [0; 4];
        for c in 0..3 {
            let a = f64::from(stops[k][c]);
            p[c] = (a + (f64::from(stops[k + 1][c]) - a) * f).round() as u8;
        }
        p[3] = if i == 0 { 0 } else { 255 };
        p
    })
}

// mappa-render.js: MAPREND.ref samples positive values in acquisition raster order.
fn reference(data: &[f32]) -> f64 {
    let positives = data.iter().copied().filter(|v| *v > 0.);
    let count = positives.clone().count();
    if count == 0 {
        return 1.;
    }
    let n = count.min(10000);
    let stride = count as f64 / n as f64;
    let mut sample = Vec::with_capacity(n);
    for (i, v) in positives.enumerate() {
        if i == (sample.len() as f64 * stride).floor() as usize {
            sample.push(v);
            if sample.len() == n {
                break;
            }
        }
    }
    sample.sort_unstable_by(f32::total_cmp);
    f64::from(sample[(n as f64 * 0.995).floor() as usize])
}

fn index(v: f32, top: f64) -> usize {
    if v.is_nan() {
        0
    } else {
        1 + (254. * (f64::from(v.max(0.)) / top).min(1.)).round() as usize
    }
}

struct Grid {
    nx: usize,
    ny: usize,
    width: usize,
    height: usize,
}

impl Grid {
    fn read(v: &serde_json::Value) -> Option<Self> {
        let axis = |key: &str| {
            let a = &v[key];
            let n = usize::try_from(a["n"].as_u64()?).ok()?;
            let step = match v["pixel"][key].as_f64() {
                Some(size) => a["step"].as_f64()? * size,
                None if v["unit"] == "mm" => a["step"].as_f64()?,
                None => 1.,
            };
            let span = n as f64 * step;
            ((1..=LIMIT).contains(&n) && span.is_finite() && span > 0.).then_some((n, span))
        };
        let (nx, x) = axis("x")?;
        let (ny, y) = axis("y")?;
        let long = nx.max(ny).max(512) as f64;
        let size = |span: f64| (long * (span / x.max(y))).round().max(1.) as usize;
        Some(Self {
            nx,
            ny,
            width: size(x),
            height: size(y),
        })
    }
}

// Nearest neighbour on enlargement. On reduction, retain the strongest cell
// whose centre lands in this pixel, as in MAPREND.draw.
fn cells(i: usize, input: usize, output: usize) -> std::ops::Range<usize> {
    if output >= input {
        let a = (2 * i + 1) * input / (2 * output);
        a..a + 1
    } else {
        let edge = |j: usize| (2 * j * input).saturating_sub(output).div_ceil(2 * output);
        edge(i)..edge(i + 1)
    }
}

// Five rows of three bits per glyph. The scale needs only scientific notation.
fn label(rows: &mut [u8], stride: usize, x: usize, y: usize, text: &str) {
    for (i, ch) in text.bytes().enumerate() {
        let glyph = match ch {
            b'0' => [7, 5, 5, 5, 7],
            b'1' => [2, 6, 2, 2, 7],
            b'2' => [7, 1, 7, 4, 7],
            b'3' => [7, 1, 7, 1, 7],
            b'4' => [5, 5, 7, 1, 1],
            b'5' => [7, 4, 7, 1, 7],
            b'6' => [7, 4, 7, 5, 7],
            b'7' => [7, 1, 2, 2, 2],
            b'8' => [7, 5, 7, 5, 7],
            b'9' => [7, 5, 7, 1, 7],
            b'E' => [7, 4, 7, 4, 7],
            b'-' => [0, 0, 7, 0, 0],
            b'.' => [0, 0, 0, 0, 2],
            b'>' => [4, 2, 1, 2, 4],
            b'=' => [0, 7, 0, 7, 0],
            _ => continue,
        };
        for dy in 0..15 {
            for dx in 0..9 {
                if glyph[dy / 3] & (4 >> (dx / 3)) != 0 {
                    let at = (y + dy) * stride + 1 + 4 * (x + i * 12 + dx);
                    rows[at..at + 4].copy_from_slice(&[27, 35, 47, 255]);
                }
            }
        }
    }
}

fn legend(rows: &mut [u8], width: usize, tab: &[Pixel; 256], top: f64, max: f64) {
    let stride = 1 + 4 * width;
    let x = width - GUTTER;
    let height = (rows.len() / stride).min(196);
    for (i, row) in rows.chunks_exact_mut(stride).take(height).enumerate() {
        row[1 + 4 * x..].fill(255);
        if max > 0. && (8..height - 8).contains(&i) {
            let t = 1. - (i - 8) as f64 / (height - 17) as f64;
            let color = tab[1 + (254. * t).round() as usize];
            for p in row[1 + 4 * (x + 8)..1 + 4 * (x + 22)].chunks_exact_mut(4) {
                p.copy_from_slice(&color);
            }
        }
    }
    if max > 0. {
        let prefix = if top < max { ">=" } else { "" };
        label(rows, stride, x + 26, 8, &format!("{prefix}{top:.2E}"));
    }
    label(rows, stride, x + 26, height - 23, "0");
}

fn raster(g: &Grid, data: &[f32]) -> Vec<u8> {
    let width = g.width + GUTTER;
    let stride = 1 + 4 * width; // PNG filter byte 0 before each row
    let mut rows = vec![0; stride * g.height.max(64)];
    let top = reference(data);
    let tab = palette();
    let columns: Vec<_> = (0..g.width).map(|x| cells(x, g.nx, g.width)).collect();
    for (y, row) in rows.chunks_exact_mut(stride).take(g.height).enumerate() {
        let ys = cells(y, g.ny, g.height);
        for (p, xs) in row[1..].chunks_exact_mut(4).zip(&columns) {
            let mut best = 0;
            for r in ys.clone() {
                for c in xs.clone() {
                    best = best.max(index(data[r * g.nx + c], top));
                }
            }
            p.copy_from_slice(&tab[best]);
        }
    }
    legend(
        &mut rows,
        width,
        &tab,
        top,
        f64::from(data.iter().copied().fold(0f32, f32::max)),
    );
    rows
}

// PNG chunk layout shared with mzlab-feat/src/chem/draw_png.rs.
fn chunk(out: &mut Vec<u8>, key: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(key);
    out.extend_from_slice(data);
    out.extend_from_slice(&mzlab_core::zip::crc32(&out[start..]).to_be_bytes());
}

/// What the image shows and how it was made, for whoever finds the file alone: the answer without its arrays. No file name (`png-meta.js` has the same rule).
fn texts(v: &serde_json::Value) -> [(&'static str, String); 3] {
    let mut what = v.clone();
    if let Some(m) = what.as_object_mut() {
        for k in ["data", "raw", "scan", "rt"] {
            m.remove(k);
        }
    }
    [
        ("Title", "Ion image".into()),
        ("Description", what.to_string()),
        ("Software", format!("mzLab {}", env!("CARGO_PKG_VERSION"))),
    ]
}

/// The text of a PNG chunk is Latin-1: any other character (a compound name) is an escape of the JSON.
fn latin(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c as u8);
        } else {
            let mut two = [0; 2];
            for u in c.encode_utf16(&mut two) {
                out.extend(format!("\\u{u:04x}").bytes());
            }
        }
    }
    out
}

pub(super) fn render(answer: &str) -> Result<Vec<u8>, String> {
    let v: serde_json::Value = serde_json::from_str(answer).map_err(|e| e.to_string())?;
    let grid = Grid::read(&v).ok_or("invalid ion image dimensions")?;
    let data = v["data"]
        .as_str()
        .and_then(mzlab_core::json::decode_f32)
        .filter(|d| d.len() == grid.nx * grid.ny && !d.iter().any(|v| v.is_infinite()))
        .ok_or("invalid ion image raster")?;
    let texts = texts(&v);
    drop(v);
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&raster(&grid, &data))
        .map_err(|e| e.to_string())?;
    let compressed = z.finish().map_err(|e| e.to_string())?;
    let mut header = [0; 13];
    header[..4].copy_from_slice(&((grid.width + GUTTER) as u32).to_be_bytes());
    header[4..8].copy_from_slice(&(grid.height.max(64) as u32).to_be_bytes());
    header[8..10].copy_from_slice(&[8, 6]); // 8-bit RGBA
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, b"IHDR", &header);
    for (key, text) in &texts {
        chunk(
            &mut png,
            b"tEXt",
            &[key.as_bytes(), &[0], &latin(text)[..]].concat(),
        );
    }
    chunk(&mut png, b"IDAT", &compressed);
    chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

#[cfg(test)]
mod tests {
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
}
