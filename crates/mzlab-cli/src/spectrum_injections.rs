//! `mzlab-cli spectrum injections FILE`: the injections of a flow injection run (`/api/injections`), each with the scans to average and the stretch of the
//! stream that is its background. `spectrum ions --injection N` reads one of them.

use mzlab_core::error::Result;

use super::{finish, level, one_file, query, At};
use crate::extract::{self, jstr, Sample};
use crate::Outcome;

pub const HELP_INJECTIONS: &str = "mzlab-cli spectrum injections: the injections of a flow injection run (FIA: a sample injected in a stream, with no column), as JSON (spectrum-injections/1).
Each one is a plug of the total ion current over the signal of the stream. A syringe gives a steady signal: `injections` is empty then, and the whole run is the sample.

usage: mzlab-cli spectrum injections FILE [--ms-level N] [--precursor MZ] [--sample ID] [--out PATH]

  --ms-level N the level (default: the file's only level; else 1, and a file without level 1 names its levels: exit 5)
  --precursor MZ the product-ion scans of this precursor only
  --sample ID the sample of a file with several (.wiff); default the first
  --out PATH  write there instead of the standard output

`base` is the signal of the stream. For each injection, in minutes: `apex` and its `height` over the stream; `window`, the scans above half the height, the ones to average (`scans`);
`span`, the whole plug above a tenth of it; `background`, a stretch of the stream before the plug (after it when nothing comes before; null when there is none).
A plug is kept when it rises over the stream by ten times the noise and by half of its signal, for three scans or more, and has a tenth of the highest one.
example: mzlab-cli spectrum injections fia.mzML
exit 0 answered (also with no injection), 1 the file could not be read, 2 usage, 4 the file is missing, 5 no such sample or level, 6 --out not writable";

fn document(s: &mut Sample, level: Option<u8>, precursor: Option<f64>) -> Result<String> {
    let whole = At::Window(f64::NEG_INFINITY, f64::INFINITY);
    let (level, _) = level::start(s, &whole, level)?;
    let mut pairs = vec![("level", level.to_string())];
    pairs.extend(precursor.map(|v| ("precursor", v.to_string())));
    let text = mzlab_core::rawinfo::handle(&mut s.routes, "/api/injections", &query(&pairs))?
        .ok_or_else(|| s.routes.unanswered(level))?;
    Ok(format!(
        "{{\"schema\":\"spectrum-injections/1\",\"file\":{},\"sample\":{},{}",
        jstr(&s.name),
        s.sample.map_or("null".to_string(), |i| i.to_string()),
        &text[1..]
    ))
}

pub fn injections(args: Vec<String>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        let values = ["--ms-level", "--precursor", "--sample", "--out"];
        let Some(p) = extract::parse(args, &values, &[])? else {
            return Ok(Err(HELP_INJECTIONS));
        };
        let file = one_file(&p, "spectrum injections")?;
        let level = p.get("--ms-level").map(|_| p.level()).transpose()?;
        Ok(Ok((
            p.sample(&file)?,
            level,
            p.num("--precursor")?,
            p.out(),
            file,
        )))
    };
    let (sample, level, precursor, out, file) = match go() {
        Ok(Ok(a)) => a,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    finish(
        extract::with_tmp("injections", |tmp| {
            let mut s = extract::open_sample(&file, sample, tmp)?;
            Ok((document(&mut s, level, precursor)?, s.note.clone()))
        }),
        &out,
    )
}
