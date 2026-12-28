//! `mzlab-cli trace tic-ion FILE --rt MIN`: the ion that makes the total ion current rise at a time, the JSON of `/api/tic_ion`
//! (`mzlab_core`, the same function as the shade under the TIC of the site and the app).

use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli trace tic-ion: the ion that makes the total ion current rise at a time (the shade under the TIC of the page).

usage: mzlab-cli trace tic-ion FILE --rt MIN[,MIN..] [--ms-level N] [--polarity +|-] [--set hr=1|0] [--sample ID] [--out PATH]

  FILE          an mzML, or any single file the app reads (.raw, .wiff, ...)
  --rt LIST     the times (minutes); each answers for its nearest scan
  --ms-level N  default 1
  --set hr=0    read the file as low resolution (nominal masses); default hr=1: accurate masses when the file has them
  --out PATH    write there instead of the standard output
  output        one tic-ion/1 for one time, an array of them for a list: {schema,level,rt,sid,ion:{mz,height,side,rise,width_min},none}
                ion: the one that rises most over the higher of its two sides, among the 30 strongest of the three scans at that time. It can
                differ from the base peak, which is often background. null when there is none, and `none` says why: tic (the total ion
                current does not rise there), ion (no ion rises enough), scan (no scans)
exit codes: 0 ok (also with no ion), 1 the file cannot answer, 2 usage, 4 a file missing or unreadable, 5 a sample id the file does not have";

struct Ask {
    file: PathBuf,
    sample: Option<u32>,
    polarity: Option<i8>,
    queries: Vec<Query>,
    many: bool,
    out: Option<PathBuf>,
}

fn read(p: &Parsed) -> Result<Ask, String> {
    let file = match p.pos.as_slice() {
        [f] => PathBuf::from(f),
        [] => return Err("trace tic-ion needs a file".into()),
        _ => return Err("trace tic-ion takes one file".into()),
    };
    let times = p.get("--rt").ok_or("trace tic-ion needs --rt")?;
    let hr = match p.get("--set") {
        None | Some("hr=1") => "",
        Some("hr=0") => "&hr=0",
        Some(_) => return Err("--set takes hr=1 or hr=0".into()),
    };
    let level = p.level()?;
    let queries = times
        .split(',')
        .map(|t| match t.trim().parse::<f64>() {
            Ok(t) if t.is_finite() => Ok(Query::parse(&format!("rt={t}&level={level}{hr}"))),
            _ => Err(format!("--rt needs minutes ({t})")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Ask {
        sample: p.sample(&file)?,
        polarity: match p.get("--polarity") {
            None => None,
            Some("+") => Some(1),
            Some("-") => Some(-1),
            Some(_) => return Err("--polarity takes + or -".into()),
        },
        many: queries.len() > 1,
        queries,
        out: p.out(),
        file,
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--rt",
        "--ms-level",
        "--polarity",
        "--set",
        "--sample",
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
    let done = extract::with_tmp("ticion", |tmp| {
        let mut s = extract::open_sample(&ask.file, ask.sample, tmp)?;
        s.routes.pol = ask.polarity;
        let mut out = Vec::new();
        for q in &ask.queries {
            let t = s.routes.mzml_route("/api/tic_ion", q, &mut s.mzml.r)?;
            out.push(t.ok_or_else(|| Error::new("err.scan.none"))?);
        }
        Ok((out.join(","), s.note))
    });
    match done {
        Err(e) => Outcome::fail_error(&e),
        Ok((t, note)) => {
            let text = if ask.many {
                format!("[{t}]\n")
            } else {
                t + "\n"
            };
            let mut o = crate::emit(text, &ask.out);
            o.stderr += &note;
            o
        }
    }
}

#[cfg(test)]
#[path = "tic_ion_cmd_tests.rs"]
mod tests;
