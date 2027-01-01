//! `spectrum export`: the MGF, MSP, MassBank record or SIRIUS `.ms` of one spectrum (`spectrum-export/1`). The CLI only selects the scan and reads its precursor, collision
//! energy, activation and time; the text is `mzlab_lib::specexport`, the function the site `.wasm` and the app call, so the three write the same bytes.

use std::path::PathBuf;

use mzlab_core::ei;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use super::{asked, At};
use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli spectrum export: the file of one spectrum as MGF, MSP, a MassBank record or a SIRIUS .ms (spectrum-export/1).

usage: mzlab-cli spectrum export FILE --format mgf|msp|massbank|sirius|amdis (--rt MIN | --rt A,B [--precursor MZ] | --scan NO) [--ms-level N] [--sample ID] [--polarity +|-] [--adduct A] [--set NAME=VALUE...] [--json] [--out PATH]
       mzlab-cli spectrum export --spectrum SPECTRUM.json --format FORMAT [...]
       mzlab-cli spectrum export [FILE] --options [--out PATH]

  --format FORMAT   the file to write (mgf, msp, massbank, sirius, amdis: the NIST MSP library AMDIS imports, nominal masses, base peak 999, RT in minutes; use --ms-level 1 for an EI scan)
  --rt MIN      the scan nearest to MIN (minutes) at --ms-level (default 2); --scan NO: the scan with that number
  --rt A,B      the mean spectrum of the scans from A to B (as `spectrum get --rt A,B`): a direct infusion, or the width of a peak. The record names the scans
                (first-last) and the energy and activation they share. Scans of several precursors: exit 5, give --precursor MZ
  --spectrum    a spectrum document instead of a file: {mz, it, prec, rt, sid, file, polarity, charge, ce, nce, act, ei, ...} or {spectra: [...]}, or the
                one `spectrum get` writes (e.g. after `--minus-rt`, to export a spectrum without its background);
                for sirius also a table {features: [{id, mz, rt, polarity, ms2: {prec, mz, it}, ms1?}]}, written as the feature-table export
  --options     the spectrum-export-options/1 document (always JSON): formats, adducts, and the MassBank instrument type the analyzers of FILE suggest
  --adduct A    the adduct of the precursor ([M+H]+, [M+Na]+, [M+NH4]+, [M+K]+, [M-H2O+H]+, [M-H]-, [M+Cl]-, [M+HCOO]-, [M+CH3COO]-); without it
                MSP and SIRIUS take the polarity's [M+H]+ or [M-H]- and say so (warning on stderr, `warnings` and `adduct.source` in the document)
                (not the MSP of a scan with no precursor or of a GC-MS file with an electron ionization source: that one says IONIZATION: EI)
  --set N=V     lr=true (no names in the file), name, formula, smiles, inchikey, inchi, cls, contributor, id, authors, license, instrument, itype,
                comment, date (YYYY.MM.DD, default today, UTC); repeat the option, a value may hold commas. A MassBank record uses them all,
                MSP name, formula, inchikey and smiles, AMDIS and SIRIUS name and formula, MGF none of them
  --json        the spectrum-export/1 document on stdout instead of the file text
  --out PATH    write the file text (or the document) there

The text on stdout is the file itself. A MassBank record needs the compound and record fields; what is missing is listed on stderr and the exit code is 1.
Exit codes: 0 written, 1 the record is incomplete, 2 usage, 4 file missing or unreadable, 5 unknown scan or sample, 6 --out not writable.";

/// Today as `YYYY.MM.DD` (UTC), the date of a record when `--set date=` gives none.
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let z = (secs / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}.{m:02}.{d:02}")
}

/// `--set NAME=VALUE` and `--adduct` as the parameter object of the engine (strings; `lr` is a boolean).
fn params(p: &Parsed) -> std::result::Result<String, String> {
    let mut items: Vec<(String, String)> = Vec::new();
    for v in p.all("--set") {
        let (k, x) = v
            .split_once('=')
            .ok_or(format!("--set needs NAME=VALUE: {v}"))?;
        items.retain(|(n, _)| n != k);
        items.push((k.to_string(), x.to_string()));
    }
    if let Some(a) = p.get("--adduct") {
        items.retain(|(n, _)| n != "adduct");
        items.push(("adduct".into(), a.to_string()));
    }
    if !items.iter().any(|(n, _)| n == "date") {
        items.push(("date".into(), today()));
    }
    let mut o = Out::default();
    o.raw("{");
    for (i, (k, x)) in items.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(k).raw(":");
        match (k.as_str(), x.as_str()) {
            ("lr", "true" | "false") => o.raw(x),
            ("lr", _) => return Err("--set lr takes true or false".into()),
            _ => o.str(x),
        };
    }
    Ok(o.raw("}").0.clone())
}

/// The spectrum document of the scan asked for: the route's peaks and what the scan record says about the precursor, time, energy and activation.
pub(super) fn spectrum_of(s: &mut extract::Sample, at: &At, level: u8) -> Result<String> {
    let a = asked(s, at, Some(level), None)?;
    let Some(i) = a.sid else {
        return super::window::document(s, a.level, a.window, &a.pairs);
    };
    // a high-resolution file is read by `/api/scan` (its own centroids and precursor); the index alone answers the low-resolution routes
    let q = super::query(&a.pairs);
    let (text, hr) = match s.routes.handle("/api/spectrum", &q)? {
        Some(t) => (t, false),
        None => {
            let sq = super::query(&[("sid", i.to_string())]);
            let t = s.routes.mzml_route("/api/scan", &sq, &mut s.mzml.r)?;
            (t.ok_or_else(|| s.routes.unanswered(level))?, true)
        }
    };
    let bad = || Error::new("error.badIndex");
    let v = parse(text.as_bytes())?;
    let nums = |k: &str| -> Result<Vec<f64>> {
        Ok(v.get(k)
            .ok_or_else(bad)?
            .arr()
            .iter()
            .filter_map(Value::f64)
            .collect())
    };
    let (mz, y) = (nums("mz")?, nums("y")?);
    let sc = &s.routes.idx.scans[i];
    let mut o = Out::default();
    o.raw("{\"mz\":").floats(&mz).raw(",\"it\":").floats(&y);
    let prec = if hr {
        // `ion`: the isolated ion, when the file's selected ion is a wrong guess
        v.get("ion").or_else(|| v.get("prec")).and_then(Value::f64)
    } else {
        sc.precursor
    };
    o.raw(",\"prec\":").opt(prec);
    o.raw(",\"rt\":").num(s.routes.idx.stated(sc.rt));
    o.raw(",\"sid\":").int(sc.number(i));
    o.raw(",\"file\":").str(&s.name);
    o.raw(",\"polarity\":").int(i64::from(sc.polarity));
    // only when the file states it: without a charge the export writes 1
    if let Some(z) = sc.charge {
        o.raw(",\"charge\":").int(z);
    }
    if let (2, Some((lo, hi))) = (sc.level, sc.iso) {
        let (survey, fragments): (Vec<_>, Vec<_>) = s
            .routes
            .idx
            .scans
            .iter()
            .filter(|scan| scan.level > 0)
            .partition(|scan| scan.level == 1);
        if let (Some((kind @ ("DIA" | "DDA"), _)), _) =
            mzlab_core::acquisition::of_file(&survey, &fragments)
        {
            o.raw(",\"acquisition\":")
                .str(kind)
                .raw(",\"window_lo\":")
                .num(lo)
                .raw(",\"window_hi\":")
                .num(hi);
        }
    }
    o.raw(",\"ce\":").opt(sc.collision_energy);
    if s.routes.nce() {
        o.raw(",\"nce\":true"); // a normalized energy (%), not eV
    }
    o.raw(",\"act\":").str(sc.act.as_deref().unwrap_or(""));
    o.raw(ei_member(s));
    Ok(o.raw("}").0.clone())
}

/// The member of a spectrum document of an electron ionisation file: its export assumes no protonated molecule.
pub(super) fn ei_member(s: &mut extract::Sample) -> &'static str {
    let ei = s.routes.idx.scans.iter().any(|x| ei::in_filter(&x.filter))
        || s.mzml
            .metadata()
            .is_ok_and(|m| ei::in_components(&m.components));
    if ei {
        ",\"ei\":true"
    } else {
        ""
    }
}

/// The stderr lines of the warnings and errors of a document, as the catalogue says them.
fn notes(doc: &Value) -> String {
    let mut s = String::new();
    for (list, label) in [("errors", "error"), ("warnings", "warning")] {
        for w in doc.get(list).map_or(&[][..], Value::arr) {
            let key = w.get("key").and_then(Value::str).unwrap_or("");
            let par = w
                .get("params")
                .map_or(&[][..], Value::entries)
                .iter()
                .map(|(k, x)| (k.clone(), x.str().unwrap_or("").to_string()))
                .collect();
            s += &format!("{label}: {}\n", crate::error_text::notice_text(key, par));
        }
    }
    s
}

/// `--precursor MZ`, which only a window takes, and `--polarity`; a usage error is the outcome to return.
pub(super) fn narrowing_of(
    p: &Parsed,
    at: &At,
) -> std::result::Result<(Option<f64>, Option<i8>), Outcome> {
    let v = p.num("--precursor").map_err(|e| Outcome::fail(&e))?;
    if v.is_some() && !matches!(at, At::Window(..)) {
        return Err(Outcome::fail(
            "--precursor picks the scans of a window: give --rt A,B",
        ));
    }
    let polarity = super::pol::option(p).map_err(|e| Outcome::fail(&e))?;
    Ok((v, polarity))
}

/// Where the scan is: `--rt MIN` (nearest), `--rt A,B` (the mean of the window) or `--scan NO`; a usage error is the outcome to return.
pub(super) fn scan_at(p: &Parsed) -> std::result::Result<At, Outcome> {
    match (p.get("--rt"), p.get("--scan")) {
        (Some(_), Some(_)) => Err(Outcome::fail("give --rt or --scan, not both")),
        (None, None) => Err(Outcome::fail("give --rt or --scan")),
        (None, Some(n)) => n
            .parse()
            .map(At::Scan)
            .map_err(|_| Outcome::fail("--scan needs a scan number")),
        (Some(r), None) => match p.window() {
            Ok(Some((a, b))) if r.contains(',') => Ok(At::Window(a, b)),
            Ok(Some((a, _))) => Ok(At::Nearest(a)),
            _ => Err(Outcome::fail("--rt needs minutes: A or A,B")),
        },
    }
}

fn is_get_doc(text: &str) -> bool {
    parse(text.as_bytes()).is_ok_and(|v| v.get("schema").and_then(Value::str) == Some("spectrum/1"))
}

/// The spectrum document asked for: the file of `--spectrum`, or the scan of FILE; a usage error is the outcome to return.
fn spectrum_doc(p: &Parsed) -> std::result::Result<Result<String>, Outcome> {
    Ok(match (p.get("--spectrum"), p.pos.as_slice()) {
        (Some(f), []) => match std::fs::read_to_string(f) {
            // the document of `spectrum get` keeps its peaks in `points`; the other documents go to the writers as they are
            Ok(t) => Ok(if is_get_doc(&t) {
                super::window::peak_doc(t)?
            } else {
                t
            }),
            Err(e) => Err(Error::new("err.export.read").with("path", format!("{f}: {e}"))),
        },
        (None, [file]) => {
            let at = scan_at(p)?;
            let only = narrowing_of(p, &at)?;
            let level = match p.get("--ms-level") {
                None => 2,
                Some(_) => p.level().map_err(|e| Outcome::fail(&e))?,
            };
            let file = PathBuf::from(file);
            let sample = p
                .sample_of("--sample", &file)
                .map_err(|e| Outcome::fail(&e))?;
            extract::with_tmp("spectrum-export", |tmp| {
                let mut s = extract::open_sample(&file, sample, tmp)?;
                (s.precursor, s.routes.pol) = only;
                spectrum_of(&mut s, &at, level)
            })
        }
        _ => {
            return Err(Outcome::fail(
                "give one FILE with --rt or --scan, or --spectrum FILE",
            ))
        }
    })
}

/// `--options [FILE]`: the spectrum-export-options/1 document (formats, adducts, the instrument type the source and analyzers of FILE suggest); always JSON.
fn options(p: &Parsed) -> Outcome {
    let analyzers = match p.pos.as_slice() {
        [] => Ok((Vec::new(), None)),
        [file] => {
            let file = PathBuf::from(file);
            let sample = match p.sample_of("--sample", &file) {
                Ok(s) => s,
                Err(e) => return Outcome::fail(&e),
            };
            extract::with_tmp("spectrum-export", |tmp| {
                let head = extract::open_sample(&file, sample, tmp)?.mzml.metadata()?;
                Ok((head.analyzers, mzlab_core::ei::source_of(&head.components)))
            })
        }
        _ => return Outcome::fail("--options takes at most one FILE"),
    };
    match analyzers {
        Ok((a, source)) => crate::emit(mzlab_lib::specexport::options_for(&a, source), &p.out()),
        Err(e) => crate::sample_select::fail(&e),
    }
}

pub fn export(args: Vec<String>) -> Outcome {
    let valued = [
        "--format",
        "--rt",
        "--scan",
        "--ms-level",
        "--precursor",
        "--polarity",
        "--sample",
        "--adduct",
        "--set",
        "--spectrum",
        "--out",
    ];
    let json = args.iter().any(|a| a == "--json");
    let go = || -> std::result::Result<_, String> {
        let Some(p) = extract::parse(args, &valued, &["--options"])? else {
            return Ok(Err(HELP));
        };
        if p.flag("--options") {
            return Ok(Ok((String::new(), String::new(), p)));
        }
        let to = p
            .get("--format")
            .ok_or("spectrum export needs --format FORMAT")?;
        if !mzlab_lib::specexport::FORMATS.contains(&to) {
            return Err(format!(
                "--format takes {}",
                mzlab_lib::specexport::FORMATS.join(", ")
            ));
        }
        let params = params(&p)?;
        Ok(Ok((to.to_string(), params, p)))
    };
    let (to, params, p) = match go() {
        Ok(Ok(x)) => x,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.flag("--options") {
        return options(&p);
    }
    let spectrum = match spectrum_doc(&p) {
        Ok(s) => s,
        Err(o) => return o,
    };
    let doc = spectrum.and_then(|sp| mzlab_lib::specexport::export_text(&to, &params, &sp));
    let doc = match doc {
        Ok(d) => d,
        Err(e) => return crate::sample_select::fail(&e),
    };
    let v = match parse(doc.as_bytes()) {
        Ok(v) => v,
        Err(e) => return crate::sample_select::fail(&e),
    };
    let stderr = notes(&v);
    if v.get("errors").is_some_and(|e| !e.arr().is_empty()) {
        let mut o = Outcome::fail("err.export.invalid");
        o.stderr = stderr;
        return o;
    }
    let body = if json {
        doc
    } else {
        v.get("text").and_then(Value::str).unwrap_or("").to_string()
    };
    let mut o = crate::emit(body, &p.out());
    if o.code == 0 {
        o.stderr = stderr;
        if let (None, [file]) = (p.get("--sample"), p.pos.as_slice()) {
            let file = std::path::Path::new(file);
            o.stderr += &crate::sample_select::members::first_hint(file, "spectrum export");
        }
    }
    o
}

#[cfg(test)]
#[path = "spectrum_export_tests.rs"]
mod tests;
