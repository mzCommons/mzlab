//! `mzlab-cli trace image FILE`: the image of one ion, or of the total ion current, over the pixels of an imaging run. The answer is that of
//! `/api/ionimage` (`mzlab_core::ion_image`, the same function as the site and the app).

use std::path::PathBuf;

use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli trace image: the image of one ion, or of the total ion current, over the pixels of an imaging run.

usage: mzlab-cli trace image FILE [--mz M [--da D | --ppm P]] [--norm none|tic] [--ms-level N] [--precursor MZ] [--polarity +|-] [--sample ID] [--format json|csv] [--out PATH]

  FILE          a file whose scans say their place: an imzML with its .ibd beside it, a Bruker flexImaging or timsTOF MALDI folder, a Waters DESI folder
  --mz M        the ion; --da D or --ppm P is half the window (default 20 ppm). Without it the total ion current
  --norm N      none (default) or tic: each scan divided by its total ion current
  --ms-level N  default the lowest level whose scans have a place
  --precursor MZ  only the product-ion scans of this precursor
  --format F    json (default) or csv: x,y,intensity,scan of the pixels that were acquired
  --out PATH    write there instead of the standard output
  output        ion-image/1 {level,mz,tol,norm,unit,x:{n,from,step},y:{n,from,step},scans,pixels,max,data,scan}; data and scan are y.n rows of x.n
                float32 (little-endian, base64): the intensity (NaN where nothing was acquired) and the index of the scan (-1 for none). Column i is at
                x.from + i * x.step, y grows downwards; unit px or mm. Several scans of one pixel: their mean, and the first scan
exit codes: 0 ok, 1 the file has no places or no scans of the level, 2 usage, 4 a file missing or unreadable, 5 a sample id the file does not have";

struct Ask {
    file: PathBuf,
    sample: Option<u32>,
    polarity: Option<i8>,
    query: Query,
    csv: bool,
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
        query: Query(q),
        csv: p.csv()?,
        out: p.out(),
        file,
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--mz",
        "--da",
        "--ppm",
        "--norm",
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
        let t = s.routes.ion_image_route(&ask.query)?.unwrap_or_default();
        let t = match ask.csv {
            true => mzlab_core::ion_image::csv(&t)?,
            false => t + "\n",
        };
        Ok((t, s.note))
    });
    match done {
        Err(e) => crate::sample_select::fail(&e),
        Ok((t, note)) => {
            let mut o = crate::emit(t, &ask.out);
            if o.code == 0 {
                o.stderr += &note;
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "image_cmd_tests.rs"]
mod tests;
