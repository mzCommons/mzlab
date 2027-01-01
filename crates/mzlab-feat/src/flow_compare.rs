//! The texts of `table.compare@1` (`compare/1`) and of its plan (`compare-plan/1`, `table compare --dry-run`): a feature table (a `.mzfeat`, or the mzmine
//! "full" CSV `features` writes) against its reference and blank columns (`mzlab_core::statcmp`). Bytes in, text out: `flow run`, `mzlab-cli table compare` and
//! the browser module `flowtab` all call these, so they write the same bytes. A parameter that is not given takes the engine's default and says so in `choices`.

#[cfg(not(target_arch = "wasm32"))]
use crate::import::read_for_compare;
use crate::import::strip_mzml;
use crate::samples::{by_name_only, identities, row_of, samples_of, Doubt, Sample};
use crate::store::{origin_from_meta, read_table, Origin};
use crate::value_state::{area_states, counts, unscaled_files};
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, write, Obj};
use mzlab_core::statcmp::{compare, plan, reference_and_blank, CmpCol, CmpIn, CmpOpts};
use mzlab_core::statistics::StatErr;

/// A table as the engine reads it: one row per feature, one column per file.
pub(crate) struct Loaded {
    pub(crate) ids: Vec<String>,
    pub(crate) mz: Vec<f64>,
    pub(crate) q3: Vec<f64>,
    pub(crate) polarity: Vec<i8>,
    pub(crate) rt: Vec<f64>,
    pub(crate) matrix: Vec<Vec<f64>>,
    /// The names the selectors see (no `.mzML`).
    pub(crate) names: Vec<String>,
    /// The names the file gave and their SHA-256 (empty for a CSV), one per name.
    origin: Origin,
    /// The files of the table with no area to read (`value_state::unscaled_files`): they have no column here.
    unscaled: Vec<String>,
    /// The choice that names the files taken by name (`note_by_name`).
    by_name: Option<Value>,
}

impl Loaded {
    /// Notes the files that take their role from `samples` by name against their SHA-256.
    pub(crate) fn note_by_name(&mut self, samples: Option<&[u8]>) -> Result<()> {
        if let Some(bytes) = samples {
            self.by_name = by_name_choice(self, &sample_rows(self, bytes)?);
        }
        Ok(())
    }

    /// The entries of `choices` about the files: one for every file left out, one for those taken by name.
    pub(crate) fn left_out(&self) -> impl Iterator<Item = Value> + '_ {
        let left = self.unscaled.iter().map(|n| {
            Obj::new()
                .put("key", text("file_left_out"))
                .put("value", text(n))
                .put("reason", text("the file has no normalisation factor (or nothing was measured in it): its areas are not known, so it is not read as a file where every feature is absent"))
                .done()
        });
        left.chain(self.by_name.clone())
    }
}

pub(crate) fn param<'a>(params: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    params
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
        .filter(|v| !v.is_null())
}

pub(crate) fn number(params: &[(String, Value)], name: &str) -> Option<f64> {
    param(params, name).and_then(Value::f64)
}

/// The selector `name` as written, or empty: no `ref` means the time-0 columns and no `blank` means no blank (`mzlab_core::statcmp_plan`).
fn selector(params: &[(String, Value)], name: &'static str) -> String {
    param(params, name)
        .and_then(Value::str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string()
}

/// A table or a samples file that cannot be read: input (exit 4), with what the reader said.
pub(crate) fn unreadable(detail: impl ToString) -> Error {
    Error::new("err.compare.input").with("detail", detail)
}

fn stat_error(e: StatErr) -> Error {
    Error::new(e.key.unwrap_or("error.badStatInput")).with("detail", e.text)
}

fn quantity(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

/// `states`: the accepted cell states of the `states` parameter (`value_state::area_states`); a cell in another state is a missing value (0). Only a `.mzfeat`
/// table has states, so a CSV with a narrower list is refused.
pub(crate) fn load(
    table: &[u8],
    name: &str,
    quantity_name: &str,
    states: Option<u8>,
) -> Result<Loaded> {
    if table.starts_with(b"MZFEAT") {
        let (t, meta) = read_table(table).map_err(|e| unreadable(e.key))?;
        let origin = origin_from_meta(&meta);
        let inputs = &origin.inputs;
        if inputs.len() != t.n_files || t.n_files == 0 {
            return Err(unreadable("the table does not name one file per column"));
        }
        let cell = |r: usize, f: usize| {
            let at = r * t.n_files + f;
            // Missing coverage or a missing normalisation factor is not evidence of absence.
            let state = t.state[at];
            if state == crate::table::CELL_NA {
                return f64::NAN;
            }
            if state == crate::table::CELL_ABSENT || !counts(states, state) {
                return 0.0;
            }
            let value = if quantity_name == "height" {
                f64::from(t.height[at])
            } else {
                t.area[at]
            };
            if value.is_finite() {
                quantity(value)
            } else {
                f64::NAN
            }
        };
        let out = unscaled_files(&t);
        let used: Vec<usize> = (0..t.n_files).filter(|&f| !out[f]).collect();
        let unscaled = (0..t.n_files).filter(|&f| out[f]);
        let unscaled = unscaled.map(|f| strip_mzml(&inputs[f].0)).collect();
        let kept = Origin {
            inputs: used.iter().map(|&f| inputs[f].clone()).collect(),
            originals: used.iter().map(|&f| origin.originals[f].clone()).collect(),
            ..Origin::default()
        };
        return Ok(Loaded {
            unscaled,
            by_name: None,
            ids: (1..=t.len()).map(|i| i.to_string()).collect(),
            mz: t.mz.clone(),
            q3: t.q3.clone(),
            polarity: t.transition_polarity.clone(),
            rt: t.rt.clone(),
            matrix: (0..t.len())
                .map(|r| used.iter().map(|&f| cell(r, f)).collect())
                .collect(),
            names: kept.inputs.iter().map(|(n, _)| strip_mzml(n)).collect(),
            origin: kept,
        });
    }
    if quantity_name == "height" {
        return Err(Error::new("err.compare.quantity"));
    }
    if states.is_some() {
        return Err(Error::new("err.compare.param").with(
            "detail",
            "--states needs a .mzfeat table, a CSV has no cell states",
        ));
    }
    csv(table, name)
}

/// The mzmine "full" CSV of the command line. The page holds `.mzfeat` tables only, so the `.wasm` leaves this reader out (it is ~130 KB of the module).
#[cfg(target_arch = "wasm32")]
fn csv(_table: &[u8], _name: &str) -> Result<Loaded> {
    Err(unreadable("the browser reads a .mzfeat table, not a CSV"))
}

#[cfg(not(target_arch = "wasm32"))]
fn csv(table: &[u8], name: &str) -> Result<Loaded> {
    let text = mzlab_core::csv_safe::decoded(table);
    if text.contains(char::REPLACEMENT_CHARACTER) {
        return Err(unreadable("the table is neither a .mzfeat nor a text CSV"));
    }
    let text = mzlab_core::csv_safe::sheet(&text);
    let t = read_for_compare(text.trim_start(), name).map_err(|e| unreadable(e.msg))?;
    if t.samples.is_empty() {
        return Err(unreadable("no datafile:<name>:area column"));
    }
    let col = |s: &str| t.samples.iter().position(|x| x == s);
    let matrix = t.features.iter().map(|f| {
        let mut row = vec![0.0; t.samples.len()];
        f.areas
            .iter()
            .filter_map(|(s, a)| col(s).map(|i| (i, a)))
            .for_each(|(i, a)| row[i] = quantity(*a));
        row
    });
    Ok(Loaded {
        unscaled: Vec::new(),
        by_name: None,
        ids: t.features.iter().map(|f| f.id.clone()).collect(),
        q3: Vec::new(),
        polarity: Vec::new(),
        mz: t.features.iter().map(|f| f.mz).collect(),
        rt: t.features.iter().map(|f| f.rt).collect(),
        matrix: matrix.collect(),
        names: t.samples.clone(),
        origin: Origin {
            inputs: t
                .samples
                .iter()
                .map(|n| (n.clone(), String::new()))
                .collect(),
            ..Origin::default()
        },
    })
}

/// `file` without its last extension (a dot that is not the first character).
fn without_extension(file: &str) -> &str {
    file.rsplit_once('.')
        .filter(|(head, _)| !head.is_empty())
        .map_or(file, |(head, _)| head)
}

/// The sample row of each column from a `samples/1` document (`samples::row_of`): by SHA-256, else by name, then without `.mzML` or the last extension (a CSV
/// names a column `NAME` for `NAME.wiff`, `NAME.raw`, ...). A row the document contradicts is an error with the name of the file.
pub(crate) fn sample_rows(l: &Loaded, samples: &[u8]) -> Result<Vec<Option<Sample>>> {
    let all = samples_of(samples).map_err(|e| unreadable(e.key))?;
    let inputs = identities(&l.origin, |sha| all.iter().any(|s| s.sha256 == sha));
    let row = |i: usize| {
        let name = &l.names[i];
        let bare = all.iter().any(|s| strip_mzml(&s.file) == *name);
        row_of(&all, &inputs, i, |s| {
            if bare {
                strip_mzml(&s.file) == *name
            } else {
                without_extension(&s.file) == name
            }
        })
        .map(Option::<&_>::cloned)
        .map_err(|e| {
            let file = &l.origin.inputs[i].0;
            unreadable(&match e {
                Doubt::Exchanged => {
                    format!("the samples file gives '{file}' the SHA-256 of another file of the table: their names were exchanged")
                }
                Doubt::Ambiguous => format!("the samples file has several different rows for '{file}'"),
            })
        })
    };
    let mut rows = (0..l.names.len()).map(row).collect::<Result<Vec<_>>>()?;
    // a re-injection is not a replicate: with its first injection in the table it takes no role in any step that reads these rows, as in `table.stats`
    let present: Vec<Sample> = rows.iter().flatten().cloned().collect();
    let own = crate::stat::sample_injections(&present);
    for (r, i) in rows.iter_mut().flatten().zip(own) {
        if i != mzlab_core::samples::Injection::Own {
            r.kind = "reinjection".to_string();
        }
    }
    Ok(rows)
}

/// The entry of `choices` for the files `sample_rows` took by name against their SHA-256; none when there is no such file.
fn by_name_choice(l: &Loaded, rows: &[Option<Sample>]) -> Option<Value> {
    let files: Vec<&str> = (0..rows.len())
        .filter(|&i| {
            let (name, sha) = &l.origin.inputs[i];
            rows[i].as_ref().is_some_and(|s| {
                by_name_only((name, sha), (&s.file, &s.sha256))
                    && l.origin.original(i) != Some(&s.sha256)
            })
        })
        .map(|i| l.origin.inputs[i].0.as_str())
        .collect();
    (!files.is_empty()).then(|| {
        Obj::new()
            .put("key", text("files_by_name"))
            .put("value", text(&files.join(", ")))
            .put("reason", text("the SHA-256 of these files is not in the samples file, so they were matched by name: a converted copy, or a file that was replaced"))
            .done()
    })
}

/// The role and time of each column from its row in the samples.
fn meta_of(l: &Loaded, rows: Vec<Option<Sample>>) -> Vec<Option<CmpCol>> {
    rows.into_iter()
        .zip(&l.names)
        .map(|(s, name)| {
            s.map(|s| CmpCol {
                name: name.clone(),
                role: Some(s.kind),
                time: s.time_min,
            })
        })
        .collect()
}

/// A table with cell states (`.mzfeat`) knows a detected peak from none, so its level of no signal is a detected value, never the median of the
/// time-0 areas; `pseudocount_rule` `median` asks for that median on any table (a table of integrated windows always takes it).
pub(crate) fn detected_rule(table: &[u8], params: &[(String, Value)]) -> bool {
    table.starts_with(b"MZFEAT")
        && param(params, "pseudocount_rule").and_then(Value::str) != Some("median")
}

/// The pseudocount of the steps that judge a feature against the time-0 columns (`table.kinetic_class`, `table.trend`, `table.pillars`) and where it comes
/// from; `of_role` gives the values of the columns with a role (`blank`, `t0`, `sample`).
pub(crate) fn level_pseudocount(
    table: &[u8],
    params: &[(String, Value)],
    floor: f64,
    of_role: &dyn Fn(&str) -> Vec<f64>,
) -> (f64, &'static str) {
    if detected_rule(table, params) {
        let cells = [of_role("t0"), of_role("sample")].concat();
        return mzlab_core::statref::detected_pseudocount(of_role("blank"), cells, floor);
    }
    mzlab_core::statref::noise_pseudocount(of_role("blank"), of_role("t0"), floor)
}

/// The table, the samples and the options of a call, as the engine takes them (`left_out` gets the choices of `Loaded::left_out`): `go` runs on them (`compare`, `plan`, or the choice of the noise rule).
fn with_inputs<T>(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    left_out: &mut Vec<Value>,
    go: impl FnOnce(&CmpIn, &CmpOpts) -> Result<T>,
) -> Result<T> {
    let q = param(params, "quantity")
        .and_then(Value::str)
        .unwrap_or("area")
        .to_string();
    let mut opts = CmpOpts {
        ref_sel: selector(params, "ref"),
        blank_sel: selector(params, "blank"),
        quantity: param(params, "quantity")
            .and_then(Value::str)
            .map(String::from),
        factor: number(params, "factor"),
        pseudo: number(params, "pseudocount"),
        floor: number(params, "floor"),
        rho_min: number(params, "rho_min"),
        response_band: number(params, "response_band"),
        row_noise: None,
        detected: detected_rule(table, params),
    };
    opts.row_noise = crate::presence_noise::from_params(params)?.filter(|_| opts.pseudo.is_none());
    let states = area_states(params).map_err(|w| {
        Error::new("err.compare.param").with(
            "detail",
            format!("--states: {w:?} is not an accepted state"),
        )
    })?;
    let mut l = load(table, name, &q, states)?;
    let rows = samples.map(|s| sample_rows(&l, s)).transpose()?;
    l.by_name = rows.as_deref().and_then(|r| by_name_choice(&l, r));
    left_out.extend(l.left_out());
    let meta = rows.map(|r| meta_of(&l, r));
    let sha = sha256_hex(table);
    let inp = CmpIn {
        path: name,
        sha256: &sha,
        ids: &l.ids,
        mz: &l.mz,
        rt: &l.rt,
        matrix: &l.matrix,
        names: &l.names,
        meta: meta.as_deref(),
    };
    go(&inp, &opts)
}

fn run(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    go: impl FnOnce(&CmpIn, &CmpOpts) -> std::result::Result<Value, StatErr>,
) -> Result<String> {
    let mut left = Vec::new();
    let mut doc = with_inputs(params, name, table, samples, &mut left, |inp, opts| {
        go(inp, opts).map_err(stat_error)
    })?;
    let fields = match &mut doc {
        Value::Obj(f) => f.as_mut_slice(),
        _ => &mut [],
    };
    if let Some((_, Value::Arr(choices))) = fields.iter_mut().find(|(k, _)| k == "choices") {
        choices.append(&mut left);
    }
    Ok(write(&doc))
}

/// The rows (m/z, RT) of a table, the names of its reference columns and whether it has a blank.
pub(crate) type Reference = (Vec<(f64, f64)>, Vec<String>, bool);

/// The rows (m/z, RT) of the table, the names of its reference columns and whether it has a blank, as `table.compare` reads them: what the noise rule needs.
pub(crate) fn reference_of(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<Reference> {
    with_inputs(
        params,
        name,
        table,
        samples,
        &mut Vec::new(),
        |inp, opts| {
            let (cols, blank) = reference_and_blank(inp, opts).map_err(stat_error)?;
            let rows = inp.mz.iter().copied().zip(inp.rt.iter().copied()).collect();
            Ok((
                rows,
                cols.iter().map(|&i| inp.names[i].clone()).collect(),
                blank,
            ))
        },
    )
}

/// The `compare/1` text of `table` (named `name`, a file name) under `params`; `samples` is an optional `samples/1` document.
pub fn compare_text(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<String> {
    run(params, name, table, samples, compare)
}

/// The `compare-plan/1` text: the columns of every role and the parameters, with nothing computed.
pub fn plan_text(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<String> {
    run(params, name, table, samples, plan)
}
