//! `mzlab-cli table card`: one HTML page for one feature (`feature-card/1`): its slots with their facts and SVG charts, what fills an empty slot, and a provenance
//! footer with the files and SHA-256, the recipe and the citation. The bytes are those of the browser (`table_card_docs` of `slots`, `card_page` of `msngrafo`) and of the app (`feat/table` `card`):
//! one engine, `mzlab_ops::run::table::core::card_html`.

use mzlab_core::error::Result;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{links_of, opener, read, samples_of, series_names};
use super::Entry;
use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table card: one HTML page for one feature, with SVG charts and a provenance footer (feature-card/1).

usage: mzlab-cli table card TABLE.mzfeat --id N [--samples FILE.json] [--links MS2LINKS.json] [--index DIR [--ppm P]] [--decisions F] [--uv F] [--json] [--out PATH]

  TABLE.mzfeat  a feature table (`features`, `flow run`, `quant`): the `id` of the first column of its CSV is --id
  --id N        the row; an id the table does not have is exit 5
  --samples F   a samples/1 document (`sample table`): kinds and times of the files (blank dashed, dark dotted, kinetics); without it they are proposed from the file names (noted on stderr)
  --links F     the ms2links/1 of features.ms2_link (`flow run`) for this table: the MS2 slot lists the links of the row
  --index DIR   the folder with the `.mzidx` of each file (`file index`, or the --out folder of `flow run`): draws the XIC of every file on one scale, the MS1 at the apex and the MS2 (row_traces/2 of `table row --traces`); without it the page holds the table's facts and says so
  --ppm P       with --index: the XIC window, as in `table row` (default: the window of the table)
  --decisions F the user's feature-decisions/1 of this row {schema, id, level, note, by, structure: {smiles, drawing, by}, accepted: {smiles, name, by, from}}:
                the decided level and the note in the header, each with its actor, and the drawing of interp/1 on the parent (drawn as by `mol draw`) in
                the Structure slot; `accepted` is the structure the user accepted (a SMILES, from: assistant|user), drawn there with its formula and mass
  --uv F        the feature-uv/1 of this row (`table uv --out F`): the UV-Vis slot gets its spectrum, lambda max and delay, as Show does on the site
  --json        print feature-card/1 {schema, id, file, bytes, sha256, traces, html}: with --out the file written and html null, without it file null and the page in html
  --out PATH    write the page there (name it .html); without it the page goes to the standard output

The page: the slots of `table slots` in their fixed order (structure, xic, kinetics, ms2, isotopes, uv, sim), each filled with its facts and chart, or empty with the step and
command that fill it, or na with the reason; then the table and every input file with SHA-256, the step versions and the recipe of the table, and the mzLab citation.
No date or time is written, so the site, the app and the CLI give the same bytes. Print it to PDF from a browser.
Example, the UV-Vis slot filled: mzlab-cli table uv t.mzfeat --id 3 --pda s.wiff --out uv.json && mzlab-cli table card t.mzfeat --id 3 --uv uv.json --out card.html
Exit codes: 0 ok; 2 usage (no --id, --ppm without --index); 3 --links is not the ms2links/1 of this table, or --decisions not a feature-decisions/1 of this row, or --uv not a feature-uv/1 of this row; 4 table, samples, links, decisions, uv or an index missing or unreadable; 5 the id is not in the table; 6 --out cannot be written.";

/// The catalog entry (in `features::TABLE`, after `table slots`).
pub(super) const ENTRY: Entry = Entry::new(
    "table card",
    "mzlab-cli table card TABLE.mzfeat --id N [--samples F] [--links F] [--index DIR] [--ppm P] [--decisions F] [--uv F] [--json] [--out PATH]   feature HTML card",
    run,
)
.schema("feature-card/1")
.exits(&[0, 2, 3, 4, 5, 6]);

struct Job {
    table: std::path::PathBuf,
    id: u32,
    samples: Option<std::path::PathBuf>,
    links: Option<std::path::PathBuf>,
    index: Option<std::path::PathBuf>,
    decisions: Option<std::path::PathBuf>,
    uv: Option<std::path::PathBuf>,
    ppm: f64,
    json: bool,
    out: Option<std::path::PathBuf>,
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let valued = [
        "--id",
        "--samples",
        "--links",
        "--index",
        "--ppm",
        "--decisions",
        "--uv",
        "--out",
    ];
    // `extract::parse` accepts `--json` everywhere without recording it
    let json = args.iter().any(|a| a == "--json");
    let Some(p) = extract::parse(args, &valued, &[])? else {
        return Ok(Err(HELP));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err("table card needs a table".into()),
        _ => return Err("table card takes one table".into()),
    };
    let id = p
        .get("--id")
        .ok_or("table card needs --id")?
        .parse::<u32>()
        .map_err(|_| "--id needs a row id (a whole number)")?;
    if p.get("--ppm").is_some() && p.get("--index").is_none() {
        return Err("--ppm is for --index DIR".into());
    }
    Ok(Ok(Job {
        table,
        id,
        samples: p.get("--samples").map(Into::into),
        links: p.get("--links").map(Into::into),
        index: p.get("--index").map(Into::into),
        decisions: p.get("--decisions").map(Into::into),
        uv: p.get("--uv").map(Into::into),
        // 0 asks for the window of the table, as `table row --traces`
        ppm: p.num("--ppm")?.unwrap_or(0.0),
        json,
        out: p.out(),
    }))
}

fn answer(j: &Job) -> Result<(String, bool)> {
    let table = read(&j.table)?;
    let size = table.len() as u64;
    let (samples, proposed) = samples_of(j.samples.as_deref(), &table)?;
    let name = j
        .table
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let traces = match &j.index {
        Some(dir) => {
            let names = series_names(&table, &samples)?;
            core::row_traces_json(
                &mut table.clone(),
                size,
                &samples,
                j.id,
                j.ppm,
                opener(dir, &names),
            )?
        }
        None => String::new(),
    };
    // the user's side, drawn natively as `molkit` draws it on the site
    let decisions = match &j.decisions {
        Some(f) => mzlab_feat::chem::card_draw::drawn(
            &String::from_utf8(read(f)?)
                .map_err(|_| mzlab_feat::card::decide::bad("schema", "not UTF-8 text"))?,
        )?,
        None => String::new(),
    };
    let page = core::card_html(
        &mut table.clone(),
        size,
        &samples,
        j.id,
        &name,
        &links_of(j.links.as_deref())?,
        &traces,
        // the answer of `table uv`, checked by the engine (`err.card.uv`)
        &links_of(j.uv.as_deref())?,
        &decisions,
        &mzlab_core::budget::sha256_hex(&table),
        &crate::citation::build(),
    )?;
    Ok((page, proposed))
}

/// The `feature-card-docs/1` of row `id` (the table's side of its card), for the assistant's structure task (`llm context REQUEST.json`).
pub(crate) fn card_docs_of(
    table: &std::path::Path,
    id: u32,
    samples: Option<&std::path::Path>,
    links: Option<&std::path::Path>,
) -> Result<String> {
    let bytes = read(table)?;
    let (samples, _) = samples_of(samples, &bytes)?;
    let name = table
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let links = links_of(links)?;
    core::card_docs(
        &mut bytes.clone(),
        bytes.len() as u64,
        &samples,
        id,
        &name,
        &links,
    )
}

/// `feature-card/1`, the answer of `--json`: the file written (`--out`), or `null` and the page itself in `html`.
fn summary(j: &Job, page: &str) -> String {
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"schema\":\"feature-card/1\",\"id\":")
        .int(i64::from(j.id))
        .raw(",\"file\":");
    match &j.out {
        Some(p) => o.str(&p.display().to_string()),
        None => o.raw("null"),
    };
    o.raw(",\"bytes\":")
        .int(page.len() as i64)
        .raw(",\"sha256\":")
        .str(&mzlab_core::budget::sha256_hex(page.as_bytes()))
        .raw(",\"traces\":")
        .raw(if j.index.is_some() { "true" } else { "false" })
        .raw(",\"html\":");
    if j.out.is_some() {
        o.raw("null");
    } else {
        o.str(page);
    }
    o.raw("}\n");
    o.0
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&j) {
        Err(e) => Outcome::fail_error(&e),
        Ok((page, proposed)) => {
            let mut o = if j.json && j.out.is_none() {
                Outcome::ok(Vec::new())
            } else {
                crate::emit(page.clone(), &j.out)
            };
            if o.code == 0 {
                if j.json {
                    o.stdout = summary(&j, &page).into_bytes();
                }
                if proposed {
                    o.stderr += "note.table.card.samples: no --samples, the types and times come from the file names\n";
                }
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_card_cmd_tests.rs"]
mod tests;
