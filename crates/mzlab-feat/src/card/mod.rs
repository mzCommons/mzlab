//! `feature-card/1`: one stand-alone HTML page for one feature (a row of a feature table). The slots of `feature-slots/1` in their fixed order, each with its
//! facts, its SVG chart when there are points (XIC of every file on one scale, kinetics, MS1 at the apex, MS2) or the step and command that fill it; a provenance
//! footer (table and input files with SHA-256, the recipe and its step versions, the trace window) and the mzLab citation. No clock and no external resource:
//! the same bytes on the site, in the app and from the CLI. The table's side (`feature-card-docs/1`: slots, row, kinetics, recipe, files) is read by
//! `mzlab_ops` (`.wasm` `slots`); the page is drawn here from it (`.wasm` `msngrafo`). Written with `H`: no `format!` and no float formatting of `core::fmt`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

use crate::samples::Sample;

mod change;
pub mod decide;
mod safe;
mod section;
mod svg;
mod uv;
mod write;

use write::H;

pub const SCHEMA: &str = "feature-card/1";
/// The table's side of the page, one JSON text: `{schema, slots, row, kinetics, recipe, files: [{file, sha256, kind, time_min}]}`.
pub const DOCS: &str = "feature-card-docs/1";

/// What the page is drawn from, all made by the engine for the same row.
struct Input<'a> {
    table: &'a str,
    table_sha256: &'a str,
    recipe: &'a str,
    /// The display version of the build (`cite::build_version`; empty: the plain version).
    build: &'a str,
}

const CSS: &str = "body{font:14px/1.4 system-ui,sans-serif;color:#1d2330;background:#fff;margin:16px auto;max-width:1100px;padding:0 12px}\
h1{font-size:20px;margin:0}h2{font-size:15px;margin:0 0 4px;display:flex;justify-content:space-between;gap:8px}h2 span{font-weight:400;font-size:12px;color:#5b6472}\
.g{display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:10px;margin:12px 0}\
section{border:1px solid #c9ced6;border-radius:6px;padding:8px}section[data-state=filled] h2 span{color:#1b6e3a}\
p{margin:3px 0}.m{color:#5b6472;font-size:12px}code{font-size:12px;overflow-wrap:anywhere}\
svg{width:100%;height:auto;display:block}svg text{font-size:10px;fill:#5b6472}.ax{stroke:#5b6472;fill:none}\
ul.lg{list-style:none;padding:0;margin:4px 0;font-size:12px;display:flex;flex-wrap:wrap;gap:2px 12px}ul.lg svg{width:24px;display:inline;vertical-align:middle}\
table{border-collapse:collapse;font-size:12px;width:100%}td,th{border-bottom:1px solid #e3e6ea;padding:2px 4px;text-align:left;vertical-align:top}\
footer{border-top:2px solid #1d2330;margin-top:12px;padding-top:6px}pre{white-space:pre-wrap;overflow-wrap:anywhere;font-size:11px}\
@media print{section{break-inside:avoid}}";

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64)
}

fn text<'v>(v: &'v Value, k: &str) -> Option<&'v str> {
    v.get(k).and_then(Value::str)
}

fn doc(t: &str) -> Result<Option<Value>> {
    if t.trim().is_empty() {
        return Ok(None);
    }
    parse(t.as_bytes())
        .map(Some)
        .map_err(|_| Error::new("error.badView"))
}

struct Ctx<'a> {
    row: &'a Value,
    kin: Option<&'a Value>,
    traces: Option<Value>,
    /// the `feature-uv/1` of the row (Show in the UV-Vis slot, `mzlab-cli table uv`), drawn in the UV-Vis section
    uv: Option<Value>,
    /// the structure of the `feature-decisions/1` given with the page, drawn in the Structure section
    structure: Option<Value>,
    /// the structure the user accepted (`accepted` of the same document), drawn in the Structure section before it
    accepted: Option<Value>,
    /// what links the row to the parent (`change` and `why` of its `interp/1`), said in the Structure section
    change: change::Change<'a>,
    samples: &'a [Sample],
}

/// The `name@version` of every step the recipe names, in the order of the text, each once.
fn step_versions(recipe: &str) -> Vec<&str> {
    let b = recipe.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'.';
    let mut out: Vec<&str> = Vec::new();
    for (i, c) in b.iter().enumerate() {
        if *c != b'@' {
            continue;
        }
        let mut a = i;
        while a > 0 && word(b[a - 1]) {
            a -= 1;
        }
        let mut z = i + 1;
        while z < b.len() && b[z].is_ascii_digit() {
            z += 1;
        }
        let w = &recipe[a..z];
        if z > i + 1 && b[a..i].contains(&b'.') && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

fn table_name<'a>(i: &Input<'a>) -> &'a str {
    if i.table.is_empty() {
        "(unnamed)"
    } else {
        i.table
    }
}

fn footer(o: &mut H, i: &Input, c: &Ctx) {
    let samples = c.samples;
    o.t("<footer><h2>Provenance</h2><p>Table ").e(table_name(i));
    o.t(" · SHA-256 <code>").e(i.table_sha256).t("</code></p>");
    if i.recipe.trim().is_empty() {
        o.p(false).t("Plan: the table records no recipe.</p>");
    } else {
        o.p(false).t("Steps: ");
        let steps = step_versions(i.recipe);
        if steps.is_empty() {
            o.t("no step version in the recipe");
        }
        for (k, s) in steps.iter().enumerate() {
            o.t(if k == 0 { "<code>" } else { ", <code>" })
                .e(s)
                .t("</code>");
        }
        o.t("</p><details><summary>Plan (the recipe of the table)</summary><pre>")
            .e(i.recipe)
            .t("</pre></details>");
    }
    match &c.traces {
        Some(t) => {
            let w = t.get("window");
            o.p(true)
                .t("Charts read from the .mzidx of the files, window ");
            o.n(w.and_then(|w| num(w, "value")), 3).t(" ");
            o.e(w.and_then(|w| text(w, "unit")).unwrap_or(""))
                .t(".</p>");
        }
        None => {
            o.p(true)
                .t("No trace was read: the page holds the table's facts only.</p>");
        }
    }
    o.t("<table><tr><th>File</th><th>Kind</th><th>Time (min)</th><th>SHA-256</th></tr>");
    for s in samples {
        o.t("<tr><td>")
            .e(&s.file)
            .t("</td><td>")
            .e(&s.kind)
            .t("</td><td>");
        o.n(s.time_min, 2)
            .t("</td><td><code>")
            .e(&s.sha256)
            .t("</code></td></tr>");
    }
    o.t("</table>").p(true).t("Made with mzLab; please cite: ");
    o.e(&mzlab_core::cite::text_for(i.build));
    o.t(". The page holds no date or time, so the site, the app and the CLI write the same bytes.</p></footer>");
}

/// The `feature-card-docs/1` of a row: its slots, `row/2`, `kin-series/1`, the recipe of the table and its files (name, SHA-256, kind, time) in the table's order.
/// `change` is the text of `interp_read::changes` for the row ("" when it was not interpreted: no key).
pub fn docs(
    slots: &str,
    change: &str,
    row: &str,
    kinetics: &str,
    recipe: &str,
    files: &[Sample],
) -> String {
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"schema\":")
        .str(DOCS)
        .raw(",\"slots\":")
        .raw(slots)
        .raw(change);
    o.raw(",\"row\":")
        .raw(row)
        .raw(",\"kinetics\":")
        .raw(kinetics);
    o.raw(",\"recipe\":").str(recipe).raw(",\"files\":[");
    for (k, s) in files.iter().enumerate() {
        o.raw(if k == 0 { "{\"file\":" } else { ",{\"file\":" })
            .str(&s.file);
        o.raw(",\"sha256\":")
            .str(&s.sha256)
            .raw(",\"kind\":")
            .str(&s.kind);
        o.raw(",\"time_min\":").opt(s.time_min).raw("}");
    }
    o.raw("]}");
    o.0
}

/// The `feature-uv/1` given with the page (empty: none), refused when it is not one or answers another row (`err.card.uv`).
fn uv_of(t: &str, id: f64) -> Result<Option<Value>> {
    let bad = |field: &'static str, detail: &str| {
        Error::new("err.card.uv")
            .with("field", field)
            .with("detail", detail.to_string())
    };
    let Some(u) = doc(t).map_err(|_| bad("schema", "not JSON"))? else {
        return Ok(None);
    };
    if text(&u, "schema") != Some("feature-uv/1") {
        return Err(bad("schema", text(&u, "schema").unwrap_or("none")));
    }
    if num(&u, "id") != Some(id) {
        let mut h = H::default();
        h.t("id ")
            .n(num(&u, "id"), 0)
            .t(", the card is of id ")
            .n(Some(id), 0);
        return Err(bad("id", &h.0));
    }
    Ok(Some(u))
}

/// The files of a `feature-card-docs/1`: name, SHA-256, kind and time (the rest of a sample is not drawn).
fn files_of(d: &Value) -> Vec<Sample> {
    d.get("files")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|f| Sample {
            file: text(f, "file").unwrap_or("").into(),
            sha256: text(f, "sha256").unwrap_or("").into(),
            kind: text(f, "kind").unwrap_or("").into(),
            time_min: num(f, "time_min"),
            replicate: 0,
            group: String::new(),
            conc: None,
            unit: None,
            order: 0,
            istd: false,
            note: String::new(),
            condition: String::new(),
            reinjection: false,
            sample_id: String::new(),
            blank_kind: None,
        })
        .collect()
}

/// The `<head>` of the page: generator, schema, title and style.
fn html_head(o: &mut H, id: f64, mz: Option<f64>, build: &str) {
    o.t("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"generator\" content=\"mzLab ");
    o.t(if build.is_empty() {
        mzlab_core::cite::VERSION
    } else {
        build
    })
    .t("\"><meta name=\"mzlab-schema\" content=\"")
    .t(SCHEMA);
    o.t("\"><title>Feature ")
        .n(Some(id), 0)
        .t(" · m/z ")
        .n(mz, 4)
        .t("</title><style>")
        .t(CSS);
}

/// The page of one row from its `feature-card-docs/1` and, when read, its `row_traces/2` (`traces`, empty: none), its `feature-uv/1` (`uv`, empty: none,
/// and the bytes are those of a page without it) and the user's `feature-decisions/1` with its picture drawn (`decisions`, `chem::card_draw::drawn`;
/// empty: none, same bytes); `table` names the table (empty: none) and `table_sha256` is the SHA-256 of its bytes; `build` is the display version
/// of the caller's build (`cite::build_version`, empty: the plain version), which the engine cannot know without changing the `.wasm` at every commit.
pub fn page(
    docs: &str,
    traces: &str,
    uv: &str,
    decisions: &str,
    table: &str,
    table_sha256: &str,
    build: &str,
) -> Result<String> {
    let bad = || Error::new("error.badView");
    let d = doc(docs)?.ok_or_else(bad)?;
    if text(&d, "schema") != Some(DOCS) {
        return Err(bad());
    }
    let (slots, row) = (
        d.get("slots").ok_or_else(bad)?,
        d.get("row").ok_or_else(bad)?,
    );
    let id = num(slots, "id").ok_or_else(bad)?;
    let traces = doc(traces)?;
    // traces of another row would draw the wrong charts
    if traces.as_ref().is_some_and(|t| num(t, "id") != Some(id)) {
        return Err(bad());
    }
    // a UV answer of another row, or not a feature-uv/1, would put another spectrum on this page
    let uv = uv_of(uv, id)?;
    let dec = decide::of(decisions, id)?;
    let files = files_of(&d);
    let part = |k| {
        dec.as_ref()
            .and_then(|d| d.get(k))
            .filter(|s| !s.is_null())
            .cloned()
    };
    let c = Ctx {
        row,
        kin: d.get("kinetics").filter(|k| !k.is_null()),
        traces,
        uv,
        structure: part("structure"),
        accepted: part("accepted"),
        change: change::Change::of(&d),
        samples: &files,
    };
    let i = Input {
        table,
        table_sha256,
        recipe: text(&d, "recipe").unwrap_or(""),
        build,
    };
    let (mz, rt) = (num(slots, "mz"), num(slots, "rt"));
    let mut o = H::default();
    html_head(&mut o, id, mz, build);
    o.t("</style></head><body><header><h1>Feature ")
        .n(Some(id), 0)
        .t(" · m/z ")
        .n(mz, 4);
    o.t(" · RT ")
        .n(rt, 2)
        .t(" min</h1>")
        .p(true)
        .t("Table ")
        .e(table_name(&i))
        .t(" · ");
    o.i(files.len() as u64).t(" files</p>");
    if let Some(d) = &dec {
        decide::head(&mut o, d);
    }
    o.t("</header><main class=\"g\">");
    for s in slots.get("slots").map_or(&[][..], Value::arr) {
        section::section(&mut o, s, &c);
    }
    o.t("</main>");
    footer(&mut o, &i, &c);
    o.t("</body></html>\n");
    Ok(o.0)
}

#[cfg(test)]
mod tests;
