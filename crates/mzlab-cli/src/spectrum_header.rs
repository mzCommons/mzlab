//! `mzlab-cli spectrum header`: header fields of one scan (`scaninfo/1`) from `Routes::scaninfo` via `Reader::scan_header` without decoding peaks.

use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_core::scaninfo::PEAK_KEYS;

use super::level::start;
use super::{one_file, scan_index, At};
use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli spectrum header: header metadata and parameters of one mass spectrum (scaninfo/1), read from the reader or mzML header without decoding peaks.

usage: mzlab-cli spectrum header FILE (--scan NO | --rt MIN) [--ms-level N] [--id CHANNEL] [--sample ID] [--resolutions] [--out PATH]

  --scan NO     scan number (`spectrum list` prints scan_no)
  --rt MIN      scan nearest to MIN (minutes) at the level; ranges (--rt A,B) are refused
  --ms-level N  MS level for --rt (default: the file's only level, else 1)
  --id CHANNEL  restrict --rt lookup to an ms:<key> or dd:<level> channel
  --sample ID   sample id of a multi-sample file (.wiff); default first
  --resolutions  add `peak_resolution` {mz, resolution} and `peak_flags` {mz, flags} (only the flagged peaks: exception, reference, merged, fragmented): what the instrument gave each centroid (Thermo Orbitrap .raw; absent when the scan has none)
  --out PATH    write there instead of stdout
exit codes: 0 ok, 2 usage, 4 input missing or unreadable, 5 scan, sample or channel not found, 6 --out not writable";

#[cfg(test)]
pub(crate) const MISSING: &[&[&str]] = &[
    &["spectrum", "header", "/nonexistent/x.mzML", "--scan", "1"],
    &["spectrum", "ions", "/nonexistent/x.mzML"],
];

const VALUES: &[&str] = &["--scan", "--rt", "--ms-level", "--id", "--sample", "--out"];

/// The resolutions (and, with them, the flags) are thousands of numbers a header rarely needs: written only on request.
const PEAKS: &str = "--resolutions";

fn at_of(p: &Parsed) -> std::result::Result<At, String> {
    match (p.get("--rt"), p.get("--scan")) {
        (Some(_), Some(_)) => Err("give --rt or --scan, not both".into()),
        (None, None) => Err("spectrum header needs --rt MIN or --scan NO".into()),
        (Some(r), None) => {
            if r.contains(',') {
                return Err("spectrum header takes a single --rt MIN, not a range".into());
            }
            match p.window()? {
                Some((a, _)) => Ok(At::Nearest(a)),
                None => Err("--rt needs a number".into()),
            }
        }
        (None, Some(n)) => Ok(At::Scan(
            n.parse::<i64>().map_err(|_| "--scan needs a scan number")?,
        )),
    }
}

fn one_header(
    file: &Path,
    sample: Option<u32>,
    at: &At,
    level: Option<u8>,
    chan: Option<&str>,
    peaks: bool,
) -> Result<(String, String)> {
    extract::with_tmp("scaninfo", |tmp| {
        let mut s = extract::open_sample(file, sample, tmp)?;
        let (lv, _) = start(&mut s, at, level)?;
        let sid = scan_index(&mut s, at, lv, level.is_some(), chan)?
            .ok_or_else(|| Error::new("err.scan.outside"))?;
        let mut raw = s.routes.scaninfo(sid, &mut s.mzml.r)?;
        let lists = PEAK_KEYS.iter().filter_map(|k| raw.rfind(k)).min();
        if let Some(at) = lists.filter(|_| !peaks) {
            raw.truncate(at);
            raw.push('}');
        }
        let body = raw
            .strip_prefix('{')
            .ok_or_else(|| Error::new("error.badIndex"))?;
        Ok((format!("{{\"schema\":\"scaninfo/1\",{body}\n"), s.note))
    })
}

pub fn header(args: Vec<String>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        let Some(p) = extract::parse(args, VALUES, &[PEAKS])? else {
            return Ok(Err(HELP));
        };
        let file = one_file(&p, "spectrum header")?;
        let at = at_of(&p)?;
        let level = p.get("--ms-level").map(|_| p.level()).transpose()?;
        Ok(Ok((
            p.sample(&file)?,
            p.out(),
            file,
            at,
            level,
            p.get("--id").map(String::from),
            p.flag(PEAKS),
        )))
    };
    let (sample, out, file, at, level, chan, peaks) = match go() {
        Ok(Ok(v)) => v,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match one_header(&file, sample, &at, level, chan.as_deref(), peaks) {
        Err(e) => crate::sample_select::fail(&e),
        Ok((doc, note)) => {
            let mut o = crate::emit(doc, &out);
            if o.code == 0 {
                o.stderr = note;
            }
            o
        }
    }
}
