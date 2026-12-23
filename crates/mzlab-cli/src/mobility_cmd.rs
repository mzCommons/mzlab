//! `mzlab-cli trace mobility FILE`: the map of m/z against ion mobility over a time window, or with `--mz` the mobilogram of one ion. The answer is
//! that of `/api/mobility` (`mzlab_core::mobility_map`, the same function as the site and the app).

use std::path::PathBuf;

use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli trace mobility: the ion mobility of a file, as a map of m/z against mobility or as the mobilogram of one ion.

usage: mzlab-cli trace mobility FILE [--rt A[,B]] [--mz M [--da D | --ppm P]] [--mz-range LO,HI] [--set NAME=VALUE,...] [--ms-level N] [--polarity +|-] [--sample ID] [--format json|csv] [--out PATH]

  FILE          a timsTOF .d folder, or an mzML or mzPeak with a mobility array or one mobility per scan
  --rt A,B      the scans with A <= rt <= B (minutes); default the whole run, which is slow on a large file; a time between two scans takes the nearest
  --mz M        the mobilogram of this ion: the intensity at each step of the ramp; --da D or --ppm P is half the window (default 20 ppm)
  --mz-range LO,HI  the m/z range of the map; default that of the level
  --set NAME=VALUE  the cells of the map: nmz, columns of m/z (default 600, at most 2000), and nmob, the most rows of mobility (default 300, at most
                1000). A row is a whole number of steps of the ramp (`steps`)
  --set z=N     with --mz: the charge of the ion, so that the apex has its CCS in square angstrom; gas=G and temp=T as in `ion ccs`
  --ms-level N  default 1
  --format F    json (default) or csv: mz,mobility,intensity of the cells that are not empty, or mobility,intensity for a mobilogram
  --out PATH    write there instead of the standard output
  output        mobility-map/1 {unit,rt0,rt1,scans,mz0,mz1,nmz,nmob,steps,sum,mob:[...],data} (data: nmob rows of nmz float32, little-endian, base64)
                or mobilogram/1 {unit,rt0,rt1,scans,mz,tol,apex:{mob,y,width,ccs},mob:[...],y:[...]}; unit k0 is 1/K0 in V s/cm2, ms a drift time
exit codes: 0 ok, 1 the file has no ion mobility or no scans of the level, 2 usage, 4 a file missing or unreadable, 5 a sample id the file does not have";

struct Ask {
    file: PathBuf,
    sample: Option<u32>,
    polarity: Option<i8>,
    query: Query,
    csv: bool,
    out: Option<PathBuf>,
}

fn pair(p: &Parsed, name: &str) -> Result<Option<(String, String)>, String> {
    let bad = || format!("{name} needs two numbers: A,B");
    let Some(v) = p.get(name) else {
        return Ok(None);
    };
    let (a, b) = v.split_once(',').ok_or_else(bad)?;
    let number = |x: &str| x.trim().parse::<f64>().is_ok_and(f64::is_finite);
    match number(a) && number(b) {
        true => Ok(Some((a.trim().into(), b.trim().into()))),
        false => Err(bad()),
    }
}

fn read(p: &Parsed) -> Result<Ask, String> {
    let file = match p.pos.as_slice() {
        [f] => PathBuf::from(f),
        [] => return Err("trace mobility needs a file".into()),
        _ => return Err("trace mobility takes one file".into()),
    };
    let ion = p.get("--mz").is_some();
    let mut q = vec![("level".to_string(), p.level()?.to_string())];
    let mut put = |k: &str, v: String| q.push((k.to_string(), v));
    if let Some((a, b)) = p.window()? {
        put("rt0", a.to_string());
        put("rt1", b.to_string());
    }
    for (option, key) in [("--mz", "mz"), ("--da", "tol"), ("--ppm", "ppm")] {
        if let Some(v) = p.num(option)? {
            put(key, v.to_string());
        }
    }
    if let Some((lo, hi)) = pair(p, "--mz-range")? {
        put("mz0", lo);
        put("mz1", hi);
    }
    for one in p.all("--set").iter().flat_map(|v| v.split(',')) {
        match one.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some((k @ ("nmz" | "nmob"), v)) if !ion && v.parse::<u32>().is_ok_and(|n| n > 0) => {
                put(k, v.into());
            }
            Some((k @ ("z" | "gas" | "temp"), v)) if ion => put(k, v.into()),
            _ if ion => return Err(format!("--set takes z, gas or temp with --mz, not {one}")),
            _ => return Err(format!("--set takes nmz=N or nmob=N, not {one}")),
        }
    }
    if ion && p.get("--mz-range").is_some() {
        return Err("--mz-range is for the map, not with --mz".into());
    }
    if !ion && (p.get("--da").is_some() || p.get("--ppm").is_some()) {
        return Err("--da and --ppm need --mz".into());
    }
    if p.get("--da").is_some() && p.get("--ppm").is_some() {
        return Err("one of --da and --ppm".into());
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
        "--rt",
        "--mz",
        "--da",
        "--ppm",
        "--mz-range",
        "--set",
        "--ms-level",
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
    let done = extract::with_tmp("mobility", |tmp| {
        let mut s = extract::open_sample(&ask.file, ask.sample, tmp)?;
        s.routes.pol = ask.polarity;
        let t = mzlab_core::mobility_map::route(&mut s.routes, &ask.query, &mut s.mzml.r)?;
        let t = match ask.csv {
            true => mzlab_core::mobility_map::csv(&t)?,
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
#[path = "mobility_cmd_tests.rs"]
mod tests;
