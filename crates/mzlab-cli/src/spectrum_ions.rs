//! `mzlab-cli spectrum ions FILE [--rt A,B]`: the ions of a direct infusion as a table, one row per ion of the mean spectrum (the engine's `/api/specions`,
//! the route the site and the app answer too). The document is `spectrum-ions/1`: the file, the window and the members of the route as they are.

use mzlab_core::error::Result;
use mzlab_core::json::{parse, write_value, Out, Value};

use super::{finish, level, one_file, query, At};
use crate::extract::{self, jstr, Parsed, Sample};
use crate::Outcome;

pub const HELP_IONS: &str = "mzlab-cli spectrum ions: one row per ion of a mean spectrum, as JSON (spectrum-ions/1) or CSV. A direct infusion (syringe, flow injection,
nanospray) has no peak in time, so `features` finds nothing sound in it: this is its table. Works at every MS level, high and unit resolution, centroid and profile.

usage: mzlab-cli spectrum ions FILE [--rt A,B | --injection N] [--minus-rt A,B[,C,D]] [--ms-level N] [--precursor MZ] [--min-rel PCT] [--sample ID] [--format json|csv] [--out PATH]

  --rt A,B    the stretch to average, in minutes; default the whole file
  --injection N the plug N of a flow injection run (`mzlab-cli spectrum injections FILE` lists them): its scans, without the signal of the stream around it
  --minus-rt A,B the stretch of the run that is background, or two of them A,B,C,D: its mean is taken off each ion, and an ion that is not over it by
              three times its scan-to-scan deviation is left out (counted in `background`)
  --ms-level N the level (default: the file's only level; else 1, and a file without level 1 names its levels: exit 5)
  --precursor MZ the product-ion scans of this precursor only
  --min-rel PCT ions under this percentage of the base peak are counted (`n_below`), not listed; default 0.1
  --sample ID the sample of a file with several (.wiff); default the first
  --format F  json (default) or csv: mz,intensity,rel_pct,scans,share_pct,rsd_pct,charge,mono_mz,isotope; with a background also background, its mean
  --out PATH  write there instead of the standard output

Each row: the m/z, the mean intensity over the scans (one without the ion counts as 0), its % of the base peak, in how many scans the ion is and their share,
the RSD % of its intensity from scan to scan, and, where the isotopes show them, its charge, the monoisotopic ion of its group and its place in it (0 = M, 1 = M+1).
example: mzlab-cli spectrum ions infusion.mzML --rt 0.5,2 --min-rel 1 --format csv
exit 0 answered, 1 the file could not be read, 2 usage, 4 the file is missing, 5 no such sample, level, scan or injection, 6 --out not writable";

/// The members of a row, in the order of the CSV: the route's key and the column.
const COLS: [(&str, &str); 10] = [
    ("mz", "mz"),
    ("intensity", "intensity"),
    ("background", "background"),
    ("rel", "rel_pct"),
    ("scans", "scans"),
    ("share", "share_pct"),
    ("rsd", "rsd_pct"),
    ("charge", "charge"),
    ("mono_mz", "mono_mz"),
    ("isotope", "isotope"),
];

fn csv_of(text: &str) -> Result<String> {
    let v = parse(text.as_bytes())?;
    let stream = v.get("background").is_some();
    let cols = || COLS.iter().filter(|c| stream || c.0 != "background");
    let mut o = cols().map(|c| c.1).collect::<Vec<_>>().join(",") + "\n";
    for row in v.get("ions").map_or(&[][..], Value::arr) {
        let cell_of = |(k, _): &(&str, &str)| {
            let mut cell = Out::default();
            match row.get(k) {
                Some(Value::Null) | None => {}
                Some(x) => write_value(&mut cell, x),
            }
            cell.0
        };
        o += &(cols().map(cell_of).collect::<Vec<_>>().join(",") + "\n");
    }
    Ok(o)
}

/// What the command line asks for.
struct Ask {
    window: Option<(f64, f64)>,
    injection: Option<f64>,
    background: Vec<f64>,
    level: Option<u8>,
    precursor: Option<f64>,
    min_rel: Option<f64>,
}

fn ask_of(p: &Parsed) -> std::result::Result<Ask, String> {
    let window = match p.get("--rt") {
        Some(r) if !r.contains(',') => {
            return Err("spectrum ions averages a stretch: give --rt A,B".into())
        }
        _ => p.window()?,
    };
    let min_rel = p.num("--min-rel")?;
    if min_rel.is_some_and(|v| !(0.0..=100.0).contains(&v)) {
        return Err("--min-rel takes a percentage, 0 to 100".into());
    }
    let injection = p.num("--injection")?;
    if injection.is_some() && (window.is_some() || p.get("--minus-rt").is_some()) {
        return Err(
            "--injection has its own window and background: leave out --rt and --minus-rt".into(),
        );
    }
    let background = match p.get("--minus-rt") {
        // one time is one scan: no deviation to judge an ion by
        Some(v) if !v.contains(',') => {
            return Err("spectrum ions takes off a stretch: give --minus-rt A,B".into())
        }
        Some(v) => {
            let ((a, b), more) = super::minus::windows(v)?;
            [a, b]
                .into_iter()
                .chain(more.map(|(c, d)| [c, d]).into_iter().flatten())
                .collect()
        }
        None => Vec::new(),
    };
    Ok(Ask {
        window,
        injection,
        background,
        level: p.get("--ms-level").map(|_| p.level()).transpose()?,
        precursor: p.num("--precursor")?,
        min_rel,
    })
}

fn document(s: &mut Sample, a: &Ask, csv: bool) -> Result<String> {
    let whole = At::Window(f64::NEG_INFINITY, f64::INFINITY);
    let (level, _) = level::start(s, &whole, a.level)?;
    let mut pairs = vec![("level", level.to_string())];
    if let Some((lo, hi)) = a.window {
        pairs.extend([("rt0", lo.to_string()), ("rt1", hi.to_string())]);
    }
    let bounds = ["bg0", "bg1", "bg2", "bg3"].into_iter().zip(&a.background);
    pairs.extend(bounds.map(|(k, v)| (k, v.to_string())));
    let more = [
        ("precursor", a.precursor),
        ("min_rel", a.min_rel),
        ("injection", a.injection),
    ];
    pairs.extend(
        more.iter()
            .filter_map(|(k, v)| v.map(|v| (*k, v.to_string()))),
    );
    let text = mzlab_core::rawinfo::handle(&mut s.routes, "/api/specions", &query(&pairs))?
        .ok_or_else(|| s.routes.unanswered(level))?;
    if csv {
        return csv_of(&text);
    }
    let rt = a.window.map_or("null".to_string(), |(lo, hi)| {
        format!("[{},{}]", extract::jnum(lo), extract::jnum(hi))
    });
    Ok(format!(
        "{{\"schema\":\"spectrum-ions/1\",\"file\":{},\"sample\":{},\"rt_min\":{rt},{}",
        jstr(&s.name),
        s.sample.map_or("null".to_string(), |i| i.to_string()),
        &text[1..]
    ))
}

pub fn ions(args: Vec<String>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        let values = [
            "--rt",
            "--injection",
            "--minus-rt",
            "--ms-level",
            "--precursor",
            "--min-rel",
            "--sample",
            "--format",
            "--out",
        ];
        let Some(p) = extract::parse(args, &values, &[])? else {
            return Ok(Err(HELP_IONS));
        };
        let file = one_file(&p, "spectrum ions")?;
        Ok(Ok((p.sample(&file)?, p.csv()?, p.out(), ask_of(&p)?, file)))
    };
    let (sample, csv, out, ask, file) = match go() {
        Ok(Ok(a)) => a,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    finish(
        extract::with_tmp("specions", |tmp| {
            let mut s = extract::open_sample(&file, sample, tmp)?;
            Ok((document(&mut s, &ask, csv)?, s.note.clone()))
        }),
        &out,
    )
}

#[cfg(test)]
#[path = "spectrum_ions_tests.rs"]
mod tests;
