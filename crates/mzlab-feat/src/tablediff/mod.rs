//! What changed between two feature tables of the same files (two parameter sets, two versions): every row of both tables lands in exactly one class,
//! `kept`, `moved`, `gained`, `lost`, `split`, `merged`, `regrouped` or `blank_changed`, with the counts, the area change of the rows kept and the
//! recipe values that differ. One function for the site (`table` `.wasm`), the app and `mzlab-cli table diff` (`tablediff/1`). Nothing is changed in
//! either table; the matching rule and every default are printed.

mod match_rows;
mod recipe_diff;
mod text;

#[cfg(test)]
mod tests;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{self, Value};

use crate::aligned::{Aligned, CELL_ABSENT, CELL_NA};
use crate::samples::Sample;
use crate::sortc::SortC;
use crate::store::{input_names, origin_from_meta, read_table_from};

pub use match_rows::{Class, Group};

/// The parameters of the comparison; every one is a `--set` name and printed in `params`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// m/z tolerance in ppm, never below `da`.
    pub ppm: f64,
    /// Floor of the m/z tolerance, Da (0.002 at high resolution, 0.3 on a unit-resolution table unless written).
    pub da: f64,
    /// RT tolerance, minutes.
    pub rt_tol: f64,
    /// A row with no partner inside the tolerances that has exactly one inside `move_factor` times them is `moved`.
    pub move_factor: f64,
    /// With `samples`: a row is at the blank level when its largest blank area times `blank_fold` reaches its largest sample area.
    pub blank_fold: f64,
    /// Compare tables of different files anyway.
    pub allow_other_files: bool,
    /// List the `kept` groups too (off: only the counts and the area change say them).
    pub list_kept: bool,
}

const DEFAULT: Params = Params {
    ppm: 5.0,
    da: 0.002,
    rt_tol: 0.1,
    move_factor: 3.0,
    blank_fold: 3.0,
    allow_other_files: false,
    list_kept: false,
};

/// Da floor of a unit-resolution table when the caller writes none.
const UNIT_DA: f64 = 0.3;

/// One table as the comparison reads it: rows, file names and SHA-256, the recipe text, whether it is unit resolution.
pub(crate) struct Side {
    pub t: Aligned,
    pub names: Vec<String>,
    pub shas: Vec<String>,
    /// The SHA-256 of the file each one is a copy of (`Origin::original`), empty when it is none: only the samples are matched by it.
    pub originals: Vec<String>,
    pub recipe: String,
    pub unit: bool,
    pub invalid: usize,
    pub damaged_areas: usize,
}

fn usable(t: &Aligned, r: usize) -> bool {
    t.mz[r].is_finite()
        && t.mz[r] > 0.0
        && t.rt[r].is_finite()
        && t.q3.get(r).is_none_or(|x| x.is_finite())
}

/// Why a table was refused, in words: the engine's key of the read error is never part of a message.
fn why_unread(e: &Error) -> &'static str {
    match e.key {
        "error.newerFormat" => "written by a newer version of mzLab",
        "error.mzfeat.tpFormat" => "its products view is in an old format, tp/1",
        _ => "damaged, or not a .mzfeat table",
    }
}

fn side<R: ReadAt>(r: &mut R, size: u64, which: &str) -> Result<Side> {
    let (t, meta) = read_table_from(r, size).map_err(|e| {
        Error::new("err.tablediff.table")
            .with("table", which)
            .with("detail", why_unread(&e))
    })?;
    // The store checks each byte range independently. Matching also needs one shared shape.
    let rows = t.len();
    let cells = t.area.len();
    if t.rt.len() != rows
        || (!t.q3.is_empty() && t.q3.len() != rows)
        || rows.checked_mul(t.n_files) != Some(cells)
        || t.state.len() != cells
        || t.height.len() != cells
        || t.apex_rt.len() != cells
        || t.width.len() != cells
    {
        return Err(Error::new("err.tablediff.table")
            .with("table", which)
            .with("detail", "inconsistent row or cell counts"));
    }
    let invalid = (0..t.len()).filter(|&r| !usable(&t, r)).count();
    if invalid > 0 && invalid == t.len() {
        return Err(Error::new("err.tablediff.table")
            .with("table", which)
            .with("detail", format!("{invalid} rows with invalid coordinates")));
    }
    let recipe = meta
        .get("recipe")
        .and_then(Value::str)
        .unwrap_or("")
        .to_string();
    let origin = origin_from_meta(&meta);
    Ok(Side {
        invalid,
        damaged_areas: t
            .area
            .iter()
            .zip(&t.state)
            .filter(|(v, state)| !v.is_finite() && !matches!(**state, CELL_ABSENT | CELL_NA))
            .count(),
        unit: crate::recipe::is_unit_text(&recipe),
        names: input_names(&meta),
        // a file without its SHA-256 is known by its name
        originals: (0..origin.inputs.len())
            .map(|k| origin.original(k).unwrap_or_default().to_string())
            .collect(),
        shas: origin
            .inputs
            .into_iter()
            .map(|(n, s)| if s.is_empty() { n } else { s })
            .collect(),
        recipe,
        t,
    })
}

/// The parameters as JSON text (`{"ppm":3,...}`, empty = defaults) over the defaults, with the names written; an unknown name or a bad value is
/// `err.tablediff.param`. `unit`: both tables are unit resolution (the Da floor default).
pub fn params_of(text: &str, unit: bool) -> Result<(Params, Vec<&'static str>)> {
    let mut p = DEFAULT;
    if unit {
        p.da = UNIT_DA;
    }
    let mut written = Vec::new();
    if text.trim().is_empty() {
        return Ok((p, written));
    }
    let v = json::parse(text.as_bytes())
        .map_err(|_| Error::new("err.tablediff.param").with("name", "(json)"))?;
    let Value::Obj(members) = &v else {
        return Err(Error::new("err.tablediff.param").with("name", "(json)"));
    };
    for (k, v) in members {
        let bad = || Error::new("err.tablediff.param").with("name", k.as_str());
        let num = v.f64().or_else(|| v.str().and_then(|s| s.parse().ok()));
        let pos = || num.filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(bad);
        let flag = || match (v.bool(), num) {
            (Some(b), _) => Ok(b),
            (None, Some(x)) if x == 0.0 || x == 1.0 => Ok(x == 1.0),
            _ => Err(bad()),
        };
        let name = match k.as_str() {
            "ppm" => ("ppm", p.ppm = pos()?).0,
            "da" => ("da", p.da = pos()?).0,
            "rt_tol" => ("rt_tol", p.rt_tol = pos()?).0,
            "move_factor" => ("move_factor", p.move_factor = pos()?.max(1.0)).0,
            "blank_fold" => ("blank_fold", p.blank_fold = pos()?).0,
            "allow_other_files" => ("allow_other_files", p.allow_other_files = flag()?).0,
            "list_kept" => ("list_kept", p.list_kept = flag()?).0,
            _ => return Err(bad()),
        };
        written.push(name);
    }
    Ok((p, written))
}

/// Sum of the areas of row `r` over the files where it has a value.
pub(crate) fn row_area(t: &Aligned, r: usize) -> Option<f64> {
    let nf = t.n_files;
    (0..nf)
        .filter(|&k| !matches!(t.state[r * nf + k], CELL_ABSENT | CELL_NA))
        .map(|k| t.area[r * nf + k])
        .map(|a| a.is_finite().then_some(a))
        .sum()
}

fn kind_by_hash<'a>(samples: &'a [Sample], hash: &str, name: &str) -> Option<&'a str> {
    let mut matching = samples.iter().filter(|x| x.sha256 == hash);
    let first = matching.next()?;
    if matching.next().is_none() {
        return Some(&first.kind);
    }
    let mut exact = samples
        .iter()
        .filter(|x| x.sha256 == hash && x.file == name);
    let row = exact.next()?;
    exact.next().is_none().then_some(row.kind.as_str())
}

/// Rows of `s` at the blank level under `samples` (`None` without both a blank and a sample among its files).
/// A row is unknown if any contributing blank or sample was not measured.
fn blank_level(s: &Side, samples: &[Sample], fold: f64) -> Option<Vec<Option<bool>>> {
    let kind = |k: usize| {
        let sha = s.shas.get(k).filter(|h| !h.is_empty() && *h != &s.names[k]);
        let original = s.originals.get(k).filter(|h| !h.is_empty());
        let listed = |hash: &&String| samples.iter().any(|x| &x.sha256 == *hash);
        if let Some(hash) = sha.filter(listed).or(original.filter(listed)) {
            return kind_by_hash(samples, hash, &s.names[k]);
        }
        let mut exact = samples.iter().filter(|x| x.file == s.names[k]);
        let x = exact.next()?;
        (exact.next().is_none() && (sha.is_none() || x.sha256.is_empty()))
            .then_some(x.kind.as_str())
    };
    let blank: Vec<usize> = (0..s.names.len())
        .filter(|&k| kind(k) == Some("blank"))
        .collect();
    let sample: Vec<usize> = (0..s.names.len())
        .filter(|&k| !matches!(kind(k), Some("blank" | "dark") | None))
        .collect();
    if blank.is_empty() || sample.is_empty() || s.names.len() != s.t.n_files {
        return None;
    }
    let nf = s.t.n_files;
    let top = |r: usize, ks: &[usize]| {
        ks.iter().try_fold(0.0f64, |m, &k| {
            let i = r * nf + k;
            match s.t.state[i] {
                CELL_NA => None,
                CELL_ABSENT => Some(m),
                _ => s.t.area[i].is_finite().then(|| m.max(s.t.area[i])),
            }
        })
    };
    Some(
        (0..s.t.len())
            .map(|r| Some(top(r, &blank)? * fold >= top(r, &sample)?))
            .collect(),
    )
}

/// `tablediff/1` (or its CSV with `csv`) of the `.mzfeat` tables `a` and `b` under `params_json`; `samples_json` (a `samples/1` text, may be empty)
/// gives the `blank_changed` class. Tables of different files (SHA-256 of the inputs) are `err.tablediff.files` unless `allow_other_files`.
pub fn table_diff<A: ReadAt, B: ReadAt>(
    (ra, size_a): (&mut A, u64),
    (rb, size_b): (&mut B, u64),
    params_json: &str,
    samples_json: &[u8],
    csv: bool,
) -> Result<String> {
    let (a, b) = (side(ra, size_a, "A")?, side(rb, size_b, "B")?);
    let (p, written) = params_of(params_json, a.unit && b.unit)?;
    let (mut sa, mut sb) = (a.shas.clone(), b.shas.clone());
    sa.sortc();
    sb.sortc();
    // Matching metadata prefixes alone do not identify all area columns.
    let same = sa.len() == a.t.n_files
        && sb.len() == b.t.n_files
        && !sa.is_empty()
        && sa.iter().all(|id| !id.trim().is_empty())
        && sa == sb;
    if !same && !p.allow_other_files {
        return Err(Error::new("err.tablediff.files")
            .with("a", a.shas.len())
            .with("b", b.shas.len())
            .with("shared", sa.iter().filter(|s| sb.contains(s)).count()));
    }
    let samples = if samples_json.iter().all(u8::is_ascii_whitespace) {
        Vec::new()
    } else {
        crate::samples::from_json(samples_json)?
    };
    let blanks = (
        blank_level(&a, &samples, p.blank_fold),
        blank_level(&b, &samples, p.blank_fold),
    );
    let blank_used = blanks.0.is_some() && blanks.1.is_some();
    let lv = if blank_used {
        (blanks.0.as_deref(), blanks.1.as_deref())
    } else {
        (None, None)
    };
    let groups = match_rows::groups(&a.t, &b.t, &p, lv);
    let how = text::How {
        written: &written,
        same,
        blank_used,
    };
    Ok(if csv {
        text::csv(&a, &b, &groups)
    } else {
        text::write(&a, &b, &p, &how, &groups)
    })
}
