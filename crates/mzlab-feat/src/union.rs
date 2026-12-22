//! `features.union`: the `.mzfeat` tables of several series written as the CSV of `mzlab-cli features` (`id, mz, rt, rt_range:min, rt_range:max`, the
//! same decimals as `export::csv_full`) and joined by `mzlab_core::series_union` into ONE target list for `quant.targets`, with the `union/1` document
//! of every merge, conflict, drop and automatic choice. The CLI executor calls `union_text`; the `flowtab` `.wasm` calls its parts (`table_polarity`,
//! `series_signs`, `signed_csv`, `signs_logged`) around the join of the `rotte` `.wasm`, so the bytes are the same. A `polarity` column is written only
//! when table signs differ or a CSV gives row signs. Row signs are never overwritten.
//! A series may also be a plain CSV target list (`plain_csv`): the marked points of the map join the table without replacing a row.

use crate::export::fix;
use crate::store::{origin_from_meta, read_table};
use crate::store_read::{open, Slice};
use crate::table::{CELL_DETECTED, CELL_FILLED, CELL_TARGETED};
use crate::tables::recipe_polarity;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::series_union::{run, Params};

/// The target list (CSV) and the `union/1` document.
#[derive(Debug, Clone)]
pub struct Made {
    pub csv: String,
    pub doc: String,
}

/// A series given as a CSV target list instead of a `.mzfeat` (the points a user marked on the map, `marked.csv`): `id,mz,rt` first, the window
/// columns optional. It is taken as written; `series_union` checks every line and names the bad one (`err.union.table`).
fn plain_csv(table: &[u8]) -> Result<Option<String>> {
    if !table.starts_with(b"id,mz,rt") {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(table);
    // The downstream reader consumes physical lines. Escaped quotes occur in pairs.
    for (i, line) in text.lines().enumerate() {
        if !line.trim_start().starts_with('#')
            && line.bytes().filter(|&b| b == b'"').count() % 2 != 0
        {
            return Err(Error::new("err.union.table")
                .with("table", "targets")
                .with("row", (i + 1).to_string())
                .with("detail", "unfinished_quote"));
        }
    }
    Ok(Some(text.into_owned()))
}

/// The CSV of one series from its `.mzfeat`: the ids are the stable row ids of the table, the window is the median RT range of the row (empty without one).
pub fn series_csv(table: &[u8]) -> Result<String> {
    if let Some(mut c) = plain_csv(table)? {
        // Keep the CSV cells and quoting intact but hide state columns from the aligned reader.
        let end = c.find('\n').unwrap_or(c.len());
        let header = c[..end].replace("datafile:", "ignored:");
        c.replace_range(..end, &header);
        return Ok(c);
    }
    let (t, _) = read_table(table)?;
    let mut out = String::from("id,mz,rt,rt_range:min,rt_range:max\n");
    for r in 0..t.len() {
        let q = (!t.meta.is_empty()).then(|| t.meta.get(r));
        let edge = |v: Option<f32>| {
            v.filter(|x| x.is_finite())
                .map_or(String::new(), |x| fix(f64::from(x), 4))
        };
        out += &format!(
            "{},{},{},{},{}\n",
            t.id(r),
            fix(t.mz[r], 5),
            fix(t.rt[r].max(0.0), 4), // a table of an older version may hold a time before the injection
            edge(q.as_ref().map(|q| q.rt_lo)),
            edge(q.as_ref().map(|q| q.rt_hi)),
        );
    }
    Ok(out)
}

/// The same table as an aligned one (`states` given): one `datafile:<F>:feature_state` column per file so `series_union` makes a series of each file and
/// keeps the rows whose state is accepted; `F` is the input name without its extension, `fileN` for a table that names none.
pub fn aligned_csv(table: &[u8]) -> Result<String> {
    // a CSV target list has no files and no states: it stays one series
    if let Some(c) = plain_csv(table)? {
        return Ok(c);
    }
    let (t, meta) = read_table(table)?;
    let names = origin_from_meta(&meta).inputs;
    let file = |k: usize| {
        names.get(k).map_or(format!("file{}", k + 1), |(n, _)| {
            n.rsplit_once('.').map_or(n.clone(), |(a, _)| a.to_string())
        })
    };
    let mut out = String::from("id,mz,rt,rt_range:min,rt_range:max");
    for k in 0..t.n_files {
        out += &format!(",datafile:{}:feature_state", file(k));
    }
    out.push('\n');
    let flat = series_csv(table)?;
    for (r, line) in flat.lines().skip(1).enumerate() {
        out += line;
        for k in 0..t.n_files {
            out += match t.state[r * t.n_files + k] {
                CELL_DETECTED => ",DETECTED",
                CELL_FILLED => ",FILLED",
                CELL_TARGETED => ",TARGETED",
                _ => ",UNKNOWN",
            };
        }
        out.push('\n');
    }
    Ok(out)
}

// Only used between the table reader and series_signs (also via flowtab). The CSV owns its polarity column.
const ROW_SIGNS: i32 = 2;

/// The polarity a `.mzfeat` was made in, from its recipe: the registry polarity of a `tp.suspects` table, else the detection polarity
/// (`tables::recipe_polarity`); 0 when the recipe does not say, 2 for a CSV with row signs.
pub fn table_polarity(table: &[u8]) -> Result<i32> {
    if let Some(csv) = plain_csv(table)? {
        return Ok(if mzlab_core::series_union::signed_targets(&csv) {
            ROW_SIGNS
        } else {
            0
        });
    }
    let meta = open(&mut Slice(table), table.len() as u64, "table")?.meta;
    let recipe = meta.get("recipe").and_then(Value::str).unwrap_or("");
    Ok(match parse(recipe.as_bytes()) {
        Ok(v) if v.get("step").and_then(Value::str) == Some("tp.suspects@1") => v
            .get("polarity")
            .and_then(Value::f64)
            .map_or(0, |p| p.signum() as i32),
        _ => recipe_polarity(recipe),
    })
}

/// The sign each series CSV carries: `+` or `-` when table signs differ or a CSV has explicit signs, else none at all (no column, the bytes of before);
/// a table of unknown polarity never gets one (its rows stay "every scan").
pub fn series_signs(pols: &[i32]) -> Vec<&'static str> {
    let mixed = pols.contains(&ROW_SIGNS) || (pols.contains(&1) && pols.contains(&-1));
    pols.iter()
        .map(|&p| match p {
            ROW_SIGNS => "",
            _ if !mixed => "",
            1.. => "+",
            ..=-1 => "-",
            0 => "",
        })
        .collect()
}

/// `csv` with a last `polarity` column of `sign` on every row; unchanged when `sign` is empty.
pub fn signed_csv(csv: String, sign: &str) -> String {
    if sign.is_empty() {
        return csv;
    }
    // line by line on the bytes (every line of `series_csv` ends with a newline); `str::lines` costs size in the `flowtab` `.wasm`
    let mut out = String::with_capacity(csv.len() + 16);
    let mut head = true;
    for c in csv.chars() {
        if c == '\n' {
            out += if head { ",polarity" } else { "," };
            out += if head { "" } else { sign };
            head = false;
        }
        out.push(c);
    }
    out
}

/// The `union/1` document with one `polarity_from_table` choice per table (`names`, `pols` in the plan order) when the polarities differ; unchanged else.
/// The choices are appended where `series_union` ends its `choices` list, right before the last member `csv` (no string holds an unescaped quote).
pub fn signs_logged(doc: String, names: &[String], pols: &[i32]) -> Result<String> {
    let signs = series_signs(pols);
    if signs.iter().all(|s| s.is_empty()) {
        return Ok(doc);
    }
    // a byte search: `str::rfind` would link the two-way searcher into the `flowtab` `.wasm`
    let pat = b"],\"csv\":\"";
    let at = doc
        .as_bytes()
        .windows(pat.len())
        .rposition(|w| w == pat)
        .ok_or_else(|| Error::new("err.union.request"))?;
    let mut o = Out::default();
    for (k, (n, s)) in names.iter().zip(&signs).enumerate() {
        let first = k == 0 && doc[..at].ends_with('[');
        o.raw(if first { "" } else { "," });
        o.raw("{\"what\":\"polarity_from_table\",\"series\":")
            .str(n)
            .raw(",\"value\":")
            .str(s)
            .raw("}");
    }
    let mut out = doc;
    out.insert_str(at, &o.0);
    Ok(out)
}

/// `tables`: `(name, .mzfeat bytes)` of each series in the order of the plan (the first fixes the RT frame); `params` the canonical parameters of the step.
pub fn union_text(params: &[(String, Value)], tables: &[(String, Vec<u8>)]) -> Result<Made> {
    let p = Params::from_json(Some(&Value::Obj(join_params(params))))?;
    // `states` asks for one series per file of each table; without it a table is one series, as it always was
    let by_file = p.states.is_some();
    let pols = tables
        .iter()
        .map(|(_, b)| table_polarity(b))
        .collect::<Result<Vec<_>>>()?;
    let signs = series_signs(&pols);
    let named = tables
        .iter()
        .zip(&signs)
        .map(|((n, b), s)| {
            let csv = if by_file {
                aligned_csv(b)?
            } else {
                series_csv(b)?
            };
            Ok((n.clone(), signed_csv(csv, s)))
        })
        .collect::<Result<Vec<_>>>()?;
    let names: Vec<String> = tables.iter().map(|(n, _)| n.clone()).collect();
    let doc = signs_logged(run(&named, &p)?, &names, &pols)?;
    let csv = parse(doc.as_bytes())
        .ok()
        .and_then(|v| v.get("csv").and_then(Value::str).map(String::from))
        .ok_or_else(|| Error::new("err.union.request"))?;
    Ok(Made { csv, doc })
}

/// The parameters of the join alone: `blank_fold` and `blank_tol` belong to the contaminant columns added afterwards (`contaminant::flag_targets`).
pub fn join_params(params: &[(String, Value)]) -> Vec<(String, Value)> {
    params
        .iter()
        .filter(|(k, _)| !BLANK_PARAMS.contains(&k.as_str()))
        .cloned()
        .collect()
}

/// The parameters of the contaminant columns of the list.
pub const BLANK_PARAMS: [&str; 2] = ["blank_fold", "blank_tol"];

#[test]
fn signed_csv_preserves_table_signs_without_rewriting_rows() {
    let csv = b"id,mz,rt,polarity\n\"a,b\",200,5,+\n";
    let p = table_polarity(csv).unwrap();
    assert_eq!(series_signs(&[1, p]), ["+", ""]);
    assert_eq!(series_signs(&[-1, p]), ["-", ""]);
    assert_eq!(table_polarity(b"id,mz,rt,polarity\na,200,5,\n").unwrap(), 0);
}

#[test]
fn state_expansion_requires_opt_in() {
    let csv =
        b"id,mz,rt,datafile:a:feature_state,datafile:b:feature_state\np,200,5,DETECTED,DETECTED\n";
    assert!(!series_csv(csv).unwrap().contains("datafile:"));
    assert_eq!(aligned_csv(csv).unwrap().as_bytes(), csv);
}

#[test]
fn quoted_notes_cannot_create_phantom_targets() {
    let bad = b"id,mz,rt,note\na,200,5,\"x\nb,201,6,\"\n";
    let good = b"id,mz,rt,note\na,200,5,\"x, \"\"y\"\"\"\n";
    for export in [series_csv, aligned_csv] {
        assert_eq!(export(bad).unwrap_err().key, "err.union.table");
        assert_eq!(export(good).unwrap().as_bytes(), good);
    }
}
