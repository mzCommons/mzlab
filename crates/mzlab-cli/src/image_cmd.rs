//! `mzlab-cli trace image FILE`: the image of one ion, of a transition, or of the total ion current, over the pixels of an imaging run. The answer is that of
//! `/api/ionimage` (`mzlab_core::ion_image`, the same function as the site and the app).

use std::path::PathBuf;

use mzlab_core::channels::Source;
use mzlab_core::error::Error;
use mzlab_core::ion_image::{has_stage, trace_image};
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed, Sample};
use crate::Outcome;

#[path = "image_png.rs"]
mod png;

pub const HELP: &str = "mzlab-cli trace image: the image of one ion, of a transition, or of the total ion current, over the pixels of an imaging run.

usage: mzlab-cli trace image FILE [--mz M [--da D | --ppm P] | --id ID] [--norm none|tic] [--z N] [--ms-level N] [--precursor MZ] [--polarity +|-] [--sample ID] [--format json|csv|png] [--out PATH]

  FILE          a file whose scans say their place: an imzML with its .ibd beside it, a Bruker flexImaging or timsTOF MALDI folder, a Waters DESI folder
  --mz M        the ion; --da D or --ppm P is half the window (default 20 ppm). Without it the total ion current
  --id ID       a transition of an MRM run, srm:<q1>><q3>[@ce] of `file channels`; tic (the default of such a run) is the sum of all
  --norm N      none (default) or tic: each scan divided by its total ion current (MRM: by the sum of its transitions)
  --z N         the section of an image of several (3D), default the first
  --ms-level N  default the lowest level whose scans have a place
  --precursor MZ  only the product-ion scans of this precursor
  --format F    json (default), csv (x,y,intensity,scan of acquired pixels, with --norm tic also raw) or png (requires --out PATH)
                PNG uses the default viridis scale and transparent gaps, and holds what it shows as text. Returns JSON with format and bytes.
  --out PATH    write there instead of the standard output
  output        ion-image/1 {level,mz,tol,norm,unit,x:{n,from,step},y:{n,from,step},scans,pixels,max,data,scan}; data and scan are y.n rows of x.n
                float32 (little-endian, base64): the intensity (NaN where nothing was acquired) and the index of the scan (-1 for none). Column i is at
                x.from + i * x.step, y grows downwards; unit px or mm. Several scans of one pixel: their mean, and the first scan.
                `pixel` {x,y} is the size of a pixel in um, when the file states it; `z` and `sections` are in an image of several; `raw` (with --norm tic)
                has the intensities before the division; `merged` {x,y} is the step of the file when the image is reduced to 2500 columns or rows. An MRM run has
                level, mz and tol null, `transition` (the text all, or {id,q1,q3,name}), `scan` counts the points of the traces, `rt` (float32) their minutes
exit codes: 0 ok, 1 the file has no places or no scans of the level, 2 usage, 4 a file missing or unreadable, 5 a sample id or a transition the file does not have";

enum Format {
    Json,
    Csv,
    Png,
}

struct Ask {
    file: PathBuf,
    sample: Option<u32>,
    polarity: Option<i8>,
    /// A channel of an MRM run.
    id: Option<String>,
    query: Query,
    format: Format,
    out: Option<PathBuf>,
}

fn read(p: &Parsed) -> Result<Ask, String> {
    let file = match p.pos.as_slice() {
        [f] => PathBuf::from(f),
        [] => return Err("trace image needs a file".into()),
        _ => return Err("trace image takes one file".into()),
    };
    let given = |name: &str| p.get(name).is_some();
    if !given("--mz") && (given("--da") || given("--ppm")) {
        return Err("--da and --ppm need --mz".into());
    }
    if given("--da") && given("--ppm") {
        return Err("one of --da and --ppm".into());
    }
    let scans = ["--mz", "--ms-level", "--precursor", "--polarity", "--z"];
    if let Some(o) = scans.iter().find(|o| given("--id") && given(o)) {
        return Err(format!(
            "--id names a transition: {o} is for a run with scans"
        ));
    }
    let mut q = Vec::new();
    if given("--ms-level") {
        q.push(("level".to_string(), p.level()?.to_string()));
    }
    let numbers = [
        ("--mz", "mz"),
        ("--da", "tol"),
        ("--ppm", "ppm"),
        ("--precursor", "precursor"),
    ];
    for (option, key) in numbers {
        if let Some(v) = p.num(option)? {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{option} must be over 0"));
            }
            q.push((key.to_string(), v.to_string()));
        }
    }
    if let Some(z) = p.num("--z")? {
        q.push(("z".to_string(), z.to_string()));
    }
    match p.get("--norm") {
        None | Some("none") => {}
        Some("tic") => q.push(("norm".into(), "tic".into())),
        Some(_) => return Err("--norm takes none or tic".into()),
    }
    let polarity = match p.get("--polarity") {
        None => None,
        Some("+") => Some(1),
        Some("-") => Some(-1),
        Some(_) => return Err("--polarity takes + or -".into()),
    };
    Ok(Ask {
        sample: p.sample(&file)?,
        polarity,
        id: p.get("--id").map(str::to_string),
        query: Query(q),
        format: match p.get("--format") {
            None | Some("json") => Format::Json,
            Some("csv") => Format::Csv,
            Some("png") if matches!(p.get("--out"), None | Some("-" | "")) => {
                return Err("--format png requires --out PATH".into());
            }
            Some("png") => Format::Png,
            _ => return Err("--format takes json, csv or png".into()),
        },
        out: p.out(),
        file,
    })
}

/// The image of the transition `id`, or of the sum of all.
fn transition(s: &mut Sample, id: &str, q: &Query) -> mzlab_core::Result<String> {
    let tr = match id {
        "tic" => "all".to_string(),
        id => {
            let channels = s.routes.canali();
            let at = channels.find(id).map(|i| channels.v[i].source.clone());
            match at {
                Some(Source::Cromatogramma(i)) => i.to_string(),
                _ => return Err(channels.unknown(id)),
            }
        }
    };
    let mut q = q.0.clone();
    q.push(("tr".into(), tr));
    trace_image(&mut s.mzml, &s.chroms, &Query(q))
}

/// An MRM run with the place of the stage: its transitions are the images.
fn of_transitions(s: &Sample) -> bool {
    s.routes.idx.scans.is_empty() && has_stage(s.chroms.iter().map(|c| c.id.as_str()))
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--mz",
        "--id",
        "--da",
        "--ppm",
        "--norm",
        "--z",
        "--ms-level",
        "--precursor",
        "--polarity",
        "--sample",
        "--format",
        "--out",
    ];
    let ask = match extract::parse(args, &valued, &[]) {
        Ok(Some(p)) => read(&p),
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Err(e),
    };
    let ask = match ask {
        Ok(a) => a,
        Err(e) => return Outcome::fail(&e),
    };
    let done = extract::with_tmp("image", |tmp| {
        let mut s = extract::open_sample(&ask.file, ask.sample, tmp)?;
        s.routes.pol = ask.polarity;
        let t = match &ask.id {
            Some(id) => transition(&mut s, id, &ask.query)?,
            None if of_transitions(&s) && ask.query.get("mz").is_none() => {
                transition(&mut s, "tic", &ask.query)?
            }
            None if of_transitions(&s) => {
                let why = "this run has transitions, not scans: name one with --id (`mzlab-cli file channels FILE` lists them)";
                return Err(Error::new("err.cli.usage").with("message", why.to_string()));
            }
            None => s.routes.ion_image_route(&ask.query)?.unwrap_or_default(),
        };
        Ok((t, s.note))
    });
    match done {
        Err(e) => crate::sample_select::fail(&e),
        Ok((t, note)) => {
            let more = said(&t, ask.query.get("z").is_some());
            let mut o = match ask.format {
                Format::Json => crate::emit(t + "\n", &ask.out),
                Format::Csv => match mzlab_core::ion_image::csv(&t) {
                    Ok(csv) => crate::emit(csv, &ask.out),
                    Err(e) => crate::sample_select::fail(&e),
                },
                Format::Png => save_png(&t, &ask.out),
            };
            if o.code == 0 {
                o.stderr += &note;
                o.stderr += &more;
            }
            o
        }
    }
}

/// What the user should know of the answer: pixels put together, a section taken by itself.
fn said(answer: &str, chosen: bool) -> String {
    let Ok(v) = mzlab_core::json::parse(answer.as_bytes()) else {
        return String::new();
    };
    let mut s = String::new();
    if v.get("merged").is_some() {
        s += "note: the image is wider or taller than 2500 pixels: each value is the mean of the pixels put together (`merged` is the step of the file)\n";
    }
    if let (Some(z), Some(all), false) = (
        v.get("z").and_then(|z| z.f64()),
        v.get("sections").map(|a| a.arr().len()),
        chosen,
    ) {
        s +=
            &format!("note: the file has {all} sections: this is z={z}, choose another with --z\n");
    }
    s
}

/// Keep binary data out of the text returned to an MCP client.
fn save_png(answer: &str, out: &Option<PathBuf>) -> Outcome {
    let bytes = match png::render(answer) {
        Ok(bytes) => bytes,
        Err(e) => return Outcome::fail(&e),
    };
    let size = bytes.len();
    let mut saved = crate::emit(bytes, out);
    if saved.code == 0 {
        saved.stdout = format!("{{\"format\":\"png\",\"bytes\":{size}}}\n").into_bytes();
    }
    saved
}

#[cfg(test)]
#[path = "image_cmd_tests.rs"]
mod tests;
