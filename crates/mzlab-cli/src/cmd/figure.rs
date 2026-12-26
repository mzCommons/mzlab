//! Export a frozen figure through the same bounded encoder as the app.
use std::fs::File;
use std::io::Read;

use mzlab_core::error::{Error, Result};
use mzlab_core::figure_scene::input::{
    encode_pdf, encode_pptx, encode_svg, Export, MAX_INPUT_BYTES,
};
use mzlab_core::figure_tiff::{Layout, TiffError};
use mzlab_core::jsonb::{text, write, Obj};

use super::Entry;
use crate::Outcome;

pub(crate) static TABLE: &[Entry] = &[Entry::new(
    "file figure",
    "mzlab-cli file figure INPUT --format pdf|svg|pptx|tiff [--width W --height H --dpi N] --out PATH [--json]   frozen figure file",
    run,
)
.schema("figure-export/1")
.exits(&[0, 1, 2, 4, 6])];

const HELP: &str = r#"mzlab-cli file figure: export one vector scene or frozen RGBA8 raster.

usage: mzlab-cli file figure SCENE.json --format pdf|svg|pptx --out PATH [--json]
       mzlab-cli file figure PIXELS.rgba --format tiff --width W --height H --dpi N --out PATH [--json]

  SCENE.json  UTF-8 JSON (up to 8 MiB), with dpi and scene. Positions are canvas pixels from the top left.
  --format pdf  PDF 1.4 with printable ASCII labels. Each pixel is 72 / dpi points.
  --format svg  UTF-8 SVG in canvas pixels. DPI (1 to 65535) does not rescale the viewBox. Fonts resolve locally.
  --format pptx  PowerPoint, one 16:9 slide. Lines and labels are shapes that can be edited, scaled to fill the slide.
  --format tiff  LZW TIFF, or uncompressed when LZW would be larger. PIXELS.rgba contains exactly
                 W * H * 4 bytes, top row first, straight RGBA8, with no header or padding.
                 The file has no alpha channel when every pixel is opaque. DPI sets both
                 resolution tags only: journals ask for 300 or more. Positive integer dimensions
                 and DPI. Up to 16777216 pixels and 4096 strips of at most 64 rows and 256 KiB each.
  --out PATH  replace a regular file or create one after validation. Use a different path from the input.
  --json      print the figure-export/1 summary to stdout after saving.

Example input:
{"dpi":300,"scene":{"width":600,"height":300,"background":null,"primitives":[{"Polyline":{"points":[[12,90],[36,24]],"width":1,"color":[0,0,0]}}]}}
"#;

fn read_scene(src: &str) -> Result<String> {
    let mut bytes = Vec::new();
    File::open(src)
        .and_then(|f| f.take(MAX_INPUT_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| Error::new("err.cli.file").with("path", src))?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Error::new("err.export.invalid").with("reason", "input_limit"));
    }
    String::from_utf8(bytes).map_err(|_| Error::new("err.export.invalid").with("reason", "utf8"))
}

// Only raw RGBA travels here: no text decoding or JSON arrays of individual pixels.
fn read_tiff(src: &str, width: u32, height: u32, dpi: u32) -> Result<Export> {
    let invalid = |reason: &str| Error::new("err.export.invalid").with("reason", reason);
    let layout = Layout::new(width, height, dpi).map_err(|e| match e {
        TiffError::Resolution => invalid("resolution"),
        TiffError::StripLimit => invalid("strip_limit"),
        _ => invalid("dimensions"),
    })?;
    let unreadable = |_| Error::new("err.cli.file").with("path", src);
    // Refuse a pipe before opening it: there may never be a writer.
    if !std::fs::metadata(src).map_err(unreadable)?.is_file() {
        return Err(Error::new("err.cli.file").with("path", src));
    }
    let mut file = File::open(src).map_err(unreadable)?;
    let size = layout.pixel_bytes();
    let meta = file.metadata().map_err(unreadable)?;
    if !meta.is_file() || meta.len() != size as u64 {
        return Err(invalid("pixel_length"));
    }
    // A concurrent resize cannot enlarge the allocation or silently add or remove a pixel.
    let mut rgba = mzlab_core::budget::try_vec(size)?;
    rgba.resize(size, 0);
    file.read_exact(&mut rgba).map_err(unreadable)?;
    if file.read(&mut [0]).map_err(unreadable)? != 0 {
        return Err(invalid("pixel_length"));
    }
    // Keep the CLI's atomic emit: at most 64 MiB input plus the exact TIFF size.
    let layout = layout
        .for_pixels(&rgba)
        .map_err(|_| invalid("pixel_length"))?;
    let mut bytes = mzlab_core::budget::try_vec(layout.file_bytes())?;
    layout
        .write(&rgba, &mut bytes)
        .map_err(|_| Error::new("error.io"))?;
    Ok(Export {
        width,
        height,
        dpi,
        bytes,
    })
}

fn tiff_options(p: &crate::extract::Parsed) -> Option<[u32; 3]> {
    let number = |flag| match p.all(flag).as_slice() {
        [s] => s.parse::<u32>().ok(),
        _ => None,
    };
    Some([number("--width")?, number("--height")?, number("--dpi")?])
}

fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(
        args,
        &["--format", "--out", "--width", "--height", "--dpi"],
        &[],
    ) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(HELP.as_bytes().to_vec()),
        Err(msg) => return Outcome::fail(&msg),
    };
    let [src] = p.pos.as_slice() else {
        return Outcome::fail("file figure needs one input file");
    };
    let format = match p.all("--format").as_slice() {
        ["pdf"] => "pdf",
        ["svg"] => "svg",
        ["pptx"] => "pptx",
        ["tiff"] => "tiff",
        _ => return Outcome::fail("file figure needs --format pdf, svg, pptx or tiff"),
    };
    // The global output guard checks input aliases for positional paths.
    if src.is_empty() || src.starts_with('-') {
        return Outcome::fail("use an input path, for example ./scene.json");
    }
    let Some(out) = p
        .out()
        .filter(|v| !v.as_os_str().is_empty() && !v.to_string_lossy().starts_with("--"))
    else {
        return Outcome::fail("file figure needs --out PATH");
    };
    if p.all("--out").len() != 1 {
        return Outcome::fail("use one output path");
    }
    let encoded = if format == "tiff" {
        let Some([w, h, dpi]) = tiff_options(&p) else {
            return Outcome::fail(
                "TIFF needs one unsigned integer each for --width, --height and --dpi",
            );
        };
        read_tiff(src, w, h, dpi)
    } else {
        if ["--width", "--height", "--dpi"]
            .iter()
            .any(|k| p.get(k).is_some())
        {
            return Outcome::fail("--width, --height and --dpi are only for TIFF");
        }
        let encode = match format {
            "svg" => encode_svg,
            "pptx" => encode_pptx,
            _ => encode_pdf,
        };
        read_scene(src).and_then(|s| encode(&s))
    };
    let export = match encoded {
        Ok(export) => export,
        Err(e) => return Outcome::fail_error(&e),
    };
    if out.exists() && !out.is_file() {
        return Outcome::fail_error(
            &Error::new("err.cli.out").with("path", out.display().to_string()),
        );
    }
    let len = export.bytes.len();
    let mut result = crate::emit(export.bytes, &Some(out));
    if json && result.code == 0 {
        let doc = Obj::new()
            .put("schema", text("figure-export/1"))
            .put("format", text(format))
            .i("width", i64::from(export.width))
            .i("height", i64::from(export.height))
            .i("dpi", i64::from(export.dpi))
            .i("bytes", len as i64)
            .done();
        result.stdout = (write(&doc) + "\n").into_bytes();
    }
    result
}

#[test]
fn figure_pdf_keeps_the_summary_separate_and_rejects_bad_input_before_writing() {
    use crate::contract_tests::{one_error, run};
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("scene.json");
    let pdf = dir.path().join("plot.pdf");
    let input = scene.to_str().unwrap();
    let output = pdf.to_str().unwrap();
    let export = |format: &str, path: &str| {
        run(&[
            "file", "figure", input, "--format", format, "--out", path, "--json",
        ])
    };
    let request = r#"{"dpi":300,"scene":{"width":600,"height":300,"background":null,"primitives":[{"Polyline":{"points":[[12,90],[36,24]],"width":1,"color":[0,0,0]}}]}}"#;
    std::fs::write(&scene, request).unwrap();
    one_error(&export("pdf", input), 2, "overwrite input");
    one_error(&export("png", output), 2, "unsupported format");
    one_error(&export("pdf", dir.path().to_str().unwrap()), 6, "directory");
    assert!(!pdf.exists());
    let svg = dir.path().join("plot.svg");
    let saved = export("svg", svg.to_str().unwrap());
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let summary: serde_json::Value = serde_json::from_slice(&saved.stdout).unwrap();
    let xml = std::fs::read_to_string(svg).unwrap();
    assert!(xml.starts_with("<svg ") && xml.contains("<polyline "));
    assert_eq!(summary["format"], "svg");
    assert_eq!(summary["bytes"], xml.len());
    let slides = dir.path().join("plot.pptx");
    let saved = export("pptx", slides.to_str().unwrap());
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let summary: serde_json::Value = serde_json::from_slice(&saved.stdout).unwrap();
    let bytes = std::fs::read(slides).unwrap();
    assert!(bytes.starts_with(b"PK"));
    assert_eq!(summary["format"], "pptx");
    assert_eq!(summary["bytes"], bytes.len());
    let ok = export("pdf", output);
    assert_eq!(ok.code, 0, "{}", ok.stderr);
    let bytes = std::fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert_eq!(
        bytes,
        mzlab_core::figure_scene::input::encode_pdf(request)
            .unwrap()
            .bytes
    );
    assert!(ok.stdout.ends_with(b"\n"));
    let summary: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(
        summary,
        serde_json::json!({
            "schema":"figure-export/1", "format":"pdf", "width":600,
            "height":300, "dpi":300, "bytes":bytes.len()
        })
    );
    for bad in [b"{}".as_slice(), &[0xff]] {
        std::fs::write(&scene, bad).unwrap();
        let err = one_error(&export("pdf", output), 1, "bad scene");
        assert_eq!(err["error_key"], "err.export.invalid");
        assert_eq!(std::fs::read(&pdf).unwrap(), bytes);
    }
    std::fs::File::create(&scene)
        .unwrap()
        .set_len(mzlab_core::figure_scene::input::MAX_INPUT_BYTES as u64 + 1)
        .unwrap();
    one_error(&export("pdf", output), 1, "oversized scene");
    assert_eq!(std::fs::read(&pdf).unwrap(), bytes);
}

#[test]
fn tiff_preserves_rgba_and_refuses_bad_requests_before_writing() {
    use crate::contract_tests::{one_error, run};
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("pixels.rgba");
    let output = dir.path().join("plot.tiff");
    let save = |path: &std::path::Path, flags: &[&str]| {
        let mut args = vec![
            "file",
            "figure",
            input.to_str().unwrap(),
            "--out",
            path.to_str().unwrap(),
            "--json",
        ];
        args.extend_from_slice(flags);
        run(&args)
    };
    let flags = [
        "--format", "tiff", "--width", "2", "--height", "1", "--dpi", "300",
    ];
    one_error(&save(&output, &flags), 4, "missing raster");
    let pixels = [17, 108, 52, 0, 22, 126, 54, 255];
    std::fs::write(&input, pixels).unwrap();
    one_error(&save(&input, &flags), 2, "overwrite raster");
    one_error(&save(&output, &flags[..6]), 2, "missing dpi");
    one_error(
        &save(&output, &[flags.as_slice(), &["--dpi", "72"]].concat()),
        2,
        "duplicate dpi",
    );
    one_error(
        &save(&output, &["--format", "pdf", "--width", "2"]),
        2,
        "raster flags on vectors",
    );
    assert!(!output.exists());
    let saved = save(&output, &flags);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let mut expected = Vec::new();
    Layout::new(2, 1, 300)
        .unwrap()
        .for_pixels(&pixels)
        .unwrap()
        .write(&pixels, &mut expected)
        .unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), expected);
    std::fs::File::create(&input)
        .unwrap()
        .set_len(64 * 1024 * 1024 + 1)
        .unwrap();
    one_error(&save(&output, &flags), 1, "oversized raster");
    assert_eq!(std::fs::read(&output).unwrap(), expected);
}
