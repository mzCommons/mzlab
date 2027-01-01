//! `mzlab-cli table row`: everything the `.mzfeat` knows about one row (`row/2`) and, with `--traces`, its XIC, MS1 and MS2 read from the `.mzidx` of the series
//! (`row_traces/2`). The bytes are those of the browser (`table_row`, `table_row_traces`) and of the app (`feat/table` `row`, `row_traces`): one engine, `mzlab_ops::run::table::core`.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::Index;
use mzlab_feat::store::{origin_from_meta, read_table_from};
use mzlab_ops::run::table::core;

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table row: everything one row of a feature table knows, for the page of one feature (row/2).

usage: mzlab-cli table row TABLE.mzfeat --id N|LIST|all [--samples FILE.json] [--links MS2LINKS.json] [--traces --index DIR [--ppm P] [--dry-run] [--iso]] [--json] [--out PATH]
       mzlab-cli table row TABLE.mzfeat --mz VALUE [--ppm N] [--rt MIN] [--json] [--out PATH]

  --mz VALUE    search main and member ions (row-mass/1). Default 5 ppm, or 0.5 Da on a unit-resolution table. Optional --rt selects ions within 0.1 min.
                Each matching family appears once. Signed ppm is relative to VALUE. CSV exports lack the member data.
  TABLE.mzfeat  a feature table (`features`, `flow run`, `quant`): the `id` of the first column of its CSV is --id
  --id N        the row; an id the table does not have is exit 5. `3,5,9` or `all` (with --traces) is a set of rows: the file a phone reads, see below; `3,` is a set of one
  --samples F   a samples/1 document (`sample table`): types and times of the files; without it they are proposed from the file names (noted on stderr)
  --links F     the ms2links/1 of features.ms2_link for this table: `ms2` of row/2 also lists the links of the row (file, SHA-256, CE, apex RT, scans, N-rule parity, auto/user)
  --traces      also row_traces/2, from the `.mzidx` of every file: the XIC of each file, the MS1 at the apex of the file with the largest area and the MS2 of the row
  --index DIR   with --traces: the folder with the `.mzidx` of each file, named after it (`a.mzML` -> `a.mzidx`; build them with `file index`), or the folder of a `flow run` (`idx-a.mzidx`)
  --ppm P       with --traces: the XIC window around the m/z of the row, ppm or minus Da (-0.35 = 0.35 Da); default: the window of the table (its Da on a unit-resolution table, 15 ppm on the other); row_traces/2 names it in `window`
  --iso         with --traces: print only the spectra of an isotope batch, {\"spectra\":[..]}: the MS1 at the apex of each row in each file with a peak, labeled
                `ID · FILE`; pipe it to `mzlab-cli ion fit - --set 'formula=F,adduct=[M+H]+'` (iso-fit-batch/1, `format=csv|xlsx`)
  --dry-run     with --traces: print row_traces_plan/1 (the ids, the `.mzidx` of every file and its bytes, `missing`, `est_bytes` of the traces) and read no trace; write nothing
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

stdout is row/2, then with --traces row_traces/2 on the next line (one document per line, each with its own bytes, the same as the site). A summary that was not computed is null.
A set (--id LIST or all, needs --traces) prints row_traces_set/1 instead and no row/2: a header `{schema, table_sha256, ppm, rows, ids}`, then one row_traces/2 per row in the order of the list. Name it `TABLE.mztraces` with --out and the phone view of the tables finds it beside the table; it holds every point of every chart, so choose ids for a large table.
Exit codes: 0 ok; 2 usage (no --id or --mz, --traces without --index, a list without --traces, a repeated id, --links with a list); 3 --links is not the ms2links/1 of this table; 4 table, samples, links or an index missing or unreadable (--dry-run: the plan rides as `report` of the error/1); 5 the id is not in the table; 6 --out cannot be written.";

/// The rows asked: one (`row/2`), or a set for the phone file (empty = every row).
enum Rows {
    One(u32),
    Set(Vec<u32>),
}

/// `--id`: a number, `all`, or a list `3,5,9` (a trailing comma makes a set of one); no id twice.
fn rows_of(text: &str) -> std::result::Result<Rows, String> {
    if text == "all" {
        return Ok(Rows::Set(Vec::new()));
    }
    let bad = |w: &str| {
        format!("--id needs a row id (a whole number), a list `3,5,9` or `all`, not {w:?}")
    };
    if !text.contains(',') {
        return text.parse().map(Rows::One).map_err(|_| bad(text));
    }
    let mut ids: Vec<u32> = Vec::new();
    for w in text.split(',').filter(|w| !w.is_empty()) {
        let id = w.trim().parse::<u32>().map_err(|_| bad(w))?;
        if ids.contains(&id) {
            return Err(format!("--id names row {id} twice"));
        }
        ids.push(id);
    }
    if ids.is_empty() {
        return Err(bad(text));
    }
    Ok(Rows::Set(ids))
}

struct Job {
    table: std::path::PathBuf,
    rows: Rows,
    samples: Option<std::path::PathBuf>,
    links: Option<std::path::PathBuf>,
    index: Option<std::path::PathBuf>,
    ppm: f64,
    dry: bool,
    iso: bool,
    out: Option<std::path::PathBuf>,
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let valued = ["--id", "--samples", "--links", "--index", "--ppm", "--out"];
    let Some(p) = extract::parse(args, &valued, &["--traces", "--dry-run", "--iso"])? else {
        return Ok(Err(HELP));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err("table row needs a table".into()),
        _ => return Err("table row takes one table".into()),
    };
    let rows = rows_of(p.get("--id").ok_or("table row needs --id")?)?;
    // 0 asks for the window of the table (`row::look`): its Da on a unit-resolution table, 15 ppm on the other
    let ppm = p.num("--ppm")?.unwrap_or(0.0);
    let traces = p.flag("--traces");
    if traces && p.get("--index").is_none() {
        return Err("--traces needs --index DIR".into());
    }
    if p.flag("--iso") && !traces {
        return Err("--iso needs --traces --index DIR".into());
    }
    if matches!(rows, Rows::Set(_)) && !traces {
        return Err("a list of ids or `all` needs --traces --index DIR".into());
    }
    if matches!(rows, Rows::Set(_)) && p.get("--links").is_some() {
        return Err("--links is for one row (row/2)".into());
    }
    if !traces && (p.get("--index").is_some() || p.get("--ppm").is_some() || p.flag("--dry-run")) {
        return Err("--index, --ppm and --dry-run are for --traces".into());
    }
    Ok(Ok(Job {
        table,
        rows,
        samples: p.get("--samples").map(Into::into),
        links: p.get("--links").map(Into::into),
        index: traces.then(|| p.get("--index").map(Into::into)).flatten(),
        ppm,
        dry: p.flag("--dry-run"),
        iso: p.flag("--iso"),
        out: p.out(),
    }))
}

/// What `table slots` and `table kinetics` ask: the table, the row, the samples file, the extra options they take and where to write.
pub(super) struct RowJob {
    pub table: std::path::PathBuf,
    pub id: u32,
    pub samples: Option<std::path::PathBuf>,
    pub parsed: extract::Parsed,
    pub out: Option<std::path::PathBuf>,
}

/// `Ok(Err(help))` for `--help`; `cmd` names the command in the messages and `extra` are its options besides `--id`, `--samples`, `--out`.
pub(super) fn row_job(
    args: Vec<String>,
    cmd: &str,
    help: &'static str,
    extra: &[&str],
) -> std::result::Result<std::result::Result<RowJob, &'static str>, String> {
    let valued: Vec<&str> = ["--id", "--samples", "--out"]
        .into_iter()
        .chain(extra.iter().copied())
        .collect();
    let Some(p) = extract::parse(args, &valued, &[])? else {
        return Ok(Err(help));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err(format!("{cmd} needs a table")),
        _ => return Err(format!("{cmd} takes one table")),
    };
    let id = p
        .get("--id")
        .ok_or(format!("{cmd} needs --id"))?
        .parse::<u32>()
        .map_err(|_| "--id needs a row id (a whole number)".to_string())?;
    Ok(Ok(RowJob {
        table,
        id,
        samples: p.get("--samples").map(Into::into),
        out: p.out(),
        parsed: p,
    }))
}

/// The `ms2links/1` text of `--links` (empty: none given).
pub(super) fn links_of(given: Option<&std::path::Path>) -> Result<String> {
    let Some(p) = given else {
        return Ok(String::new());
    };
    String::from_utf8(read(p)?)
        .map_err(|_| Error::new("err.cli.file").with("path", p.display().to_string()))
}

pub(super) fn read(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path.display(), &e))
}

/// The `samples/1` text and whether it was proposed: the given file, else `propose` over the names and SHA-256 of the files the table records.
pub(crate) fn samples_of(given: Option<&std::path::Path>, table: &[u8]) -> Result<(String, bool)> {
    if let Some(p) = given {
        let text = String::from_utf8(read(p)?)
            .map_err(|_| Error::new("err.cli.file").with("path", p.display().to_string()))?;
        return Ok((text, false));
    }
    let (_, meta) = read_table_from(&mut table.to_vec(), table.len() as u64)?;
    let files = origin_from_meta(&meta)
        .inputs
        .iter()
        .map(|(n, s)| {
            format!(
                "{{\"name\":{},\"sha256\":{}}}",
                mzlab_core::jsonb::write(&mzlab_core::jsonb::text(n)),
                mzlab_core::jsonb::write(&mzlab_core::jsonb::text(s))
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    Ok((
        core::samples_json(&format!("{{\"files\":[{files}]}}"))?,
        true,
    ))
}

/// The `.mzidx` of each file of `names` in `dir`: the one `flow run` wrote for it (its `plan.json` and `prov.json` say under which root),
/// else `STEM.mzidx` (the extension of the file replaced), `idx-STEM.mzidx` (a file the run folder says nothing about), else `NAME.mzidx`.
pub(super) fn index_paths(dir: &std::path::Path, names: &[String]) -> Vec<std::path::PathBuf> {
    let roots = crate::cmd::flow::FileRoots::load(dir);
    names
        .iter()
        .map(|name| {
            let base = std::path::Path::new(name)
                .file_name()
                .map_or(name.to_string(), |n| n.to_string_lossy().into_owned());
            let stem = base.rsplit_once('.').map_or(base.as_str(), |(s, _)| s);
            let mapped = roots.mapped(name);
            let mut tries: Vec<String> = mapped
                .iter()
                .flatten()
                .map(|r| format!("idx-{r}.mzidx"))
                .collect();
            tries.push(format!("{stem}.mzidx"));
            if mapped.is_none() {
                tries.push(format!("idx-{stem}.mzidx"));
            }
            tries
                .iter()
                .map(|n| dir.join(n))
                .find(|p| p.exists())
                .unwrap_or_else(|| dir.join(format!("{base}.mzidx")))
        })
        .collect()
}

/// The names of the files of the series, in the order of the table: those it records, else those of the samples.
pub(super) fn series_names(table: &[u8], samples: &str) -> Result<Vec<String>> {
    let names = mzlab_feat::store::table_names(&mut table.to_vec(), table.len() as u64)?;
    if !names.is_empty() {
        return Ok(names);
    }
    Ok(mzlab_feat::samples::from_json(samples.as_bytes())?
        .into_iter()
        .map(|s| s.file)
        .collect())
}

/// Opens the `.mzidx` of file `k` of `names` in `dir` (`err.cli.file` when it is missing).
pub(super) fn opener<'a>(
    dir: &'a std::path::Path,
    names: &'a [String],
) -> impl Fn(usize) -> Result<Index<std::fs::File>> + 'a {
    let paths = index_paths(dir, names);
    move |k| {
        let p = paths.get(k).cloned().unwrap_or_else(|| dir.join(".mzidx"));
        let f =
            std::fs::File::open(&p).map_err(|e| crate::error_text::file_error(p.display(), &e))?;
        let n = f.metadata().map_or(0, |m| m.len());
        Index::open(f, n)
    }
}

/// The dry run: `row_traces_plan/1` from the table and the sizes of the `.mzidx` on disk (none is opened), and the first missing one.
fn plan(j: &Job, dir: &std::path::Path) -> Result<(String, Option<String>)> {
    let table = read(&j.table)?;
    let (samples, _) = samples_of(j.samples.as_deref(), &table)?;
    let files: Vec<_> = index_paths(dir, &series_names(&table, &samples)?)
        .into_iter()
        .map(|p| {
            let bytes = std::fs::metadata(&p)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len());
            mzlab_feat::rowset::IndexAt {
                path: p.display().to_string(),
                bytes,
            }
        })
        .collect();
    let ids = match &j.rows {
        Rows::One(id) => vec![*id],
        Rows::Set(ids) => ids.clone(),
    };
    let size = table.len() as u64;
    let text = core::row_traces_plan_text(&mut table.clone(), size, &samples, &ids, j.ppm, &files)?;
    Ok((
        text,
        files
            .into_iter()
            .find(|f| f.bytes.is_none())
            .map(|f| f.path),
    ))
}

fn answer(j: &Job) -> Result<(String, bool)> {
    let table = read(&j.table)?;
    let size = table.len() as u64;
    let (samples, proposed) = samples_of(j.samples.as_deref(), &table)?;
    let dir = j.index.as_deref();
    if let (true, Some(dir)) = (j.iso, dir) {
        let ids = match &j.rows {
            Rows::One(id) => vec![*id],
            Rows::Set(ids) => ids.clone(),
        };
        let names = series_names(&table, &samples)?;
        let text = mzlab_ops::run::table::iso::row_iso_spectra_text(
            &mut table.clone(),
            size,
            &samples,
            &ids,
            opener(dir, &names),
        )?;
        return Ok((text, proposed));
    }
    let (id, text) = match (&j.rows, dir) {
        (Rows::Set(ids), Some(dir)) => {
            let names = series_names(&table, &samples)?;
            let text = core::row_traces_set_text(
                &mut table.clone(),
                size,
                &samples,
                ids,
                j.ppm,
                opener(dir, &names),
            )?;
            return Ok((text, proposed));
        }
        (Rows::One(id), _) => (
            *id,
            core::row_json(
                &mut table.clone(),
                size,
                &samples,
                *id,
                &links_of(j.links.as_deref())?,
            )?,
        ),
        (Rows::Set(_), None) => {
            unreachable!("a set needs --traces, checked when the arguments are read")
        }
    };
    let mut text = text;
    if let Some(dir) = dir {
        let names = series_names(&table, &samples)?;
        let traces = core::row_traces_json(
            &mut table.clone(),
            size,
            &samples,
            id,
            j.ppm,
            opener(dir, &names),
        )?;
        text = format!("{text}\n{traces}");
    }
    Ok((text + "\n", proposed))
}

fn mass(args: Vec<String>) -> std::result::Result<Outcome, String> {
    use mzlab_ops::run::table::find_mass::{default_ppm, search, Query};
    let keys = ["--mz", "--ppm", "--rt", "--out"];
    let Some(p) = extract::parse(args, &keys, &[])? else {
        return Ok(Outcome::ok(format!("{HELP}\n").into_bytes()));
    };
    let [table] = p.pos.as_slice() else {
        return Err("table row --mz needs one table".into());
    };
    if keys.iter().any(|k| p.all(k).len() > 1) {
        return Err("give each option only once".into());
    }
    let given = p.num("--ppm")?;
    let mut q = Query {
        mz: p.num("--mz")?.ok_or("--mz needs a mass")?,
        ppm: given.unwrap_or(1.0),
        rt: p.num("--rt")?,
    };
    if !q.valid() {
        return Err("use positive --mz and --ppm and non-negative --rt".into());
    }
    let found = read(std::path::Path::new(table)).and_then(|bytes| {
        let (mut at, size) = (mzlab_feat::store::Slice(&bytes), bytes.len() as u64);
        if given.is_none() {
            q.ppm = default_ppm(&mut at, size, q.mz);
        }
        search(&mut at, size, q)
    });
    Ok(match found {
        Ok(t) => crate::emit(t, &p.out()),
        Err(e) => Outcome::fail_error(&e),
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--mz") {
        return mass(args).unwrap_or_else(|e| Outcome::fail(&e));
    }
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if let (true, Some(dir)) = (j.dry, j.index.as_deref()) {
        return match plan(&j, dir) {
            Err(e) => Outcome::fail_error(&e),
            Ok((t, None)) => Outcome::ok(t.into_bytes()),
            // exit 4 as the run would; the plan rides as `report` of the error/1
            Ok((t, Some(path))) => {
                let mut o = Outcome::fail_error(&Error::new("err.cli.file").with("path", path));
                o.stdout = t.into_bytes();
                o
            }
        };
    }
    match answer(&j) {
        Err(e) => Outcome::fail_error(&e),
        Ok((t, proposed)) => {
            let mut o = crate::emit(t, &j.out);
            if proposed && o.code == 0 {
                o.stderr += "note.table.row.samples: no --samples, the types and times come from the file names\n";
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_row_cmd_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "table_row_axis_tests.rs"]
mod axis_tests;

#[cfg(test)]
#[path = "table_row_dry_tests.rs"]
mod dry_tests;

#[cfg(test)]
#[path = "table_row_mass_tests.rs"]
mod mass_tests;
