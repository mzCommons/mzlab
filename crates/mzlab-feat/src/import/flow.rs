//! An external table (mzMine, MS-DIAL, FBMN/GNPS2) as the run folder of a Flow result, the one `flow save` packs (`docs/agenti/flow-package.md`): a plan with
//! no step, the record of the import, the `.mzfeat`, the samples, the names, and `import.json` (`flow-import/1`: the external id of every row, all that the
//! reader took and what was lost). Nothing is computed: a value the table does not give stays empty. The same files in any order give the same bytes.

use std::borrow::Cow;

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{build_agent, prov_json, value_text, Activity, Agent, Artifact, Run};
use mzlab_core::json::{Out, Value};
use mzlab_core::samples::{self, table_to_json};
use mzlab_core::step::DataType;

use super::model::{Feature, Table};
use super::{build, detect, loss, pol_of, table_json, ImportError, InFile};
use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};
use crate::attrib::MAX_ALTERNATIVES;
use crate::store::{write_table_like, Origin};

pub const SCHEMA: &str = "flow-import/1";
const STEP: &str = "table.import@1";
/// The member of the body that is the standards file of `lipids`; no file of a user has a `/` in its name.
const STANDARDS: &str = "lipids/standards.csv";

/// The files of the run folder and the report to show before they are saved.
pub struct Imported {
    pub files: Vec<(&'static str, Vec<u8>)>,
    /// `flow-import/1` without the rows and the source table: what was read and what was lost.
    pub report: String,
}

struct Source<'a> {
    name: &'a str,
    kind: &'static str,
    sha256: String,
    bytes: usize,
}

fn refused(e: ImportError) -> Error {
    Error::new("err.run.input").with("detail", e.msg)
}

/// The samples once each, in the order of the table, and how many names came twice.
fn sample_names(t: &Table) -> (Vec<String>, usize) {
    let mut out: Vec<String> = Vec::with_capacity(t.samples.len());
    for s in &t.samples {
        if !out.contains(s) {
            out.push(s.clone());
        }
    }
    let twice = t.samples.len() - out.len();
    (out, twice)
}

/// The features in the order that defines the row ids: m/z, then retention time, then the order of the source.
fn in_id_order(t: &Table) -> Vec<&Feature> {
    let mut rows: Vec<&Feature> = t.features.iter().collect();
    crate::sortc::by(&mut rows, |a, b| {
        a.mz.total_cmp(&b.mz).then(a.rt.total_cmp(&b.rt))
    });
    rows
}

fn aligned(rows: &[&Feature], names: &[String]) -> Aligned {
    let mut a = Aligned::with_capacity(names.len(), rows.len());
    for f in rows {
        a.mz.push(f.mz);
        a.rt.push(f.rt);
        for n in names {
            let area = f.areas.iter().find(|(s, _)| s == n).map(|(_, v)| *v);
            let seen = f.detected.as_ref().is_none_or(|d| d.contains(n));
            a.state.push(match area {
                None => CELL_ABSENT,
                Some(_) if seen => CELL_DETECTED,
                Some(_) => CELL_FILLED,
            });
            a.area.push(area.unwrap_or(0.0));
            a.height.push(if area.is_some() { f32::NAN } else { 0.0 });
            a.apex_rt.push(f32::NAN);
            a.width.push(f32::NAN);
        }
    }
    a
}

/// The roles and times the names say, then what MS-DIAL writes above its header.
fn samples_text(t: &Table, names: &[String]) -> String {
    let files: Vec<_> = names
        .iter()
        .map(|n| (n.clone(), String::new(), String::new()))
        .collect();
    let mut list = samples::propose(&files);
    for s in list.iter_mut() {
        let Some((_, info)) = t.about.iter().find(|(n, _)| *n == s.file) else {
            continue;
        };
        let kind = match info.kind.as_str() {
            "blank" => "blank",
            "qc" => "qc",
            "standard" => "std",
            _ => s.kind.as_str(),
        };
        if kind != s.kind {
            s.kind = kind.to_string();
            s.set_time(None, "min");
        }
        s.group.clone_from(&info.class);
        if let Some(n) = info.order.filter(|n| *n >= 1.0 && n.fract() == 0.0) {
            s.order = n as u32;
        }
    }
    table_to_json(&samples::Table {
        samples: list,
        ..Default::default()
    })
}

/// The name of a row and its other candidates: the matches in the order of the reader, never an analogue. A name of another program has no mzLab level.
fn names_of(f: &Feature) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for a in f.ann.iter().filter(|a| !a.flag("analog")) {
        let name = Some(a.text("cleanName")).filter(|n| !n.is_empty());
        let name = name.unwrap_or(a.text("name"));
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out.truncate(1 + MAX_ALTERNATIVES);
    out
}

fn polarity(t: &Table) -> &'static str {
    match t.pol {
        0 => "",
        p if p > 0 => "positive",
        _ => "negative",
    }
}

/// The list `table attrib --identities` reads; `None` when the table says neither a name nor a polarity.
fn identities(rows: &[&Feature], polarity: &str) -> Option<String> {
    let mut o = Out::default();
    for (r, f) in rows.iter().enumerate() {
        let names = names_of(f);
        if names.is_empty() && polarity.is_empty() {
            continue;
        }
        o.raw(if o.0.is_empty() { "[" } else { "," })
            .raw("{\"id\":")
            .int(r as i64 + 1)
            .raw(",\"level\":\"\",\"name\":")
            .str(names.first().unwrap_or(&""))
            .raw(",\"polarity\":")
            .str(polarity)
            .raw(",\"alternatives\":[");
        for (k, n) in names.iter().skip(1).enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(n);
        }
        o.raw("]}");
    }
    (!o.0.is_empty()).then(|| o.0 + "]\n")
}

/// The head of `flow-import/1`, open at its end.
fn report(t: &Table, sources: &[Source], names: &[String], losses: &[loss::Loss]) -> Out {
    let mut o = Out::default();
    o.raw("{\"schema\":").str(SCHEMA).raw(",\"program\":");
    o.str(&t.program).raw(",\"polarity\":");
    match polarity(t) {
        "" => o.raw("null"),
        p => o.str(p),
    };
    o.raw(",\"files\":[");
    for (i, s) in sources.iter().enumerate() {
        o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(s.name)
            .raw(",\"kind\":")
            .str(s.kind)
            .raw(",\"bytes\":")
            .int(s.bytes as i64)
            .raw(",\"sha256\":")
            .str(&s.sha256)
            .raw(",\"used\":")
            .raw(if t.used.iter().any(|u| u == s.name) {
                "true}"
            } else {
                "false}"
            });
    }
    o.raw("],\"features\":").int(t.features.len() as i64);
    o.raw(",\"samples\":[");
    for (i, n) in names.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(n);
    }
    o.raw("],\"loss\":");
    loss::write(&mut o, losses);
    o
}

fn plan(sources: &[Source]) -> String {
    let mut o = Out::default();
    o.raw("{\"format\":\"mzflow/2\",\"inputs\":[");
    for (i, s) in sources.iter().enumerate() {
        o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(s.name)
            .raw(",\"sha256\":")
            .str(&s.sha256)
            .raw(",\"bytes\":")
            .int(s.bytes as i64)
            .raw("}");
    }
    o.raw("],\"steps\":[]}\n");
    o.0
}

fn data_type(kind: &str) -> DataType {
    match kind {
        "mgf" => DataType::Spectra,
        "gnps-library" | "mzmine-annotations" => DataType::Candidates,
        "gnps-network" | "mzmine-edges" => DataType::Report,
        _ => DataType::Table,
    }
}

/// The record of the import: the source files, the two things made from them and the reader that made them.
fn record(
    agent: &Agent,
    plan: &str,
    t: &Table,
    sources: &[Source],
    made: &[(&str, &str, &[u8])],
) -> String {
    let artifact = |name: &str, bytes: usize, sha256: String, ty| Artifact {
        sha256,
        bytes: bytes as u64,
        ty,
        label: Some(name.to_string()),
    };
    let used = |s: &&Source| t.used.iter().any(|u| u == s.name);
    let inputs = sources.iter().filter(used).map(|s| {
        let a = artifact(s.name, s.bytes, s.sha256.clone(), data_type(s.kind));
        (format!("file:{}", s.name), a)
    });
    let mut entities: Vec<(String, Artifact)> = inputs.collect();
    let reads = entities.iter().map(|e| e.0.clone()).collect();
    for (port, name, bytes) in made {
        let ty = DataType::from_name(port).unwrap_or(DataType::Report);
        let a = artifact(name, bytes.len(), sha256_hex(bytes), ty);
        entities.push((format!("import.{port}"), a));
    }
    let params = vec![
        ("polarity".to_string(), Value::Str(polarity(t).into())),
        ("program".to_string(), Value::Str(t.program.clone())),
    ];
    let activity = Activity {
        instance: "import".into(),
        step: STEP.into(),
        algorithm: None,
        preset: None,
        params_sha256: sha256_hex(value_text(&Value::Obj(params.clone())).as_bytes()),
        params,
        estimates: vec![],
        by_file: vec![],
        origin: vec![],
        files: vec![],
        states: 0,
        used: reads,
        generated: made.iter().map(|m| format!("import.{}", m.0)).collect(),
        ms: 0.0,
        heap_peak_bytes: None,
        mem: None,
        warnings: vec![],
        error: None,
        cached: false,
        references: vec![],
    };
    let run = Run {
        entities,
        activities: vec![activity],
        skipped: vec![],
    };
    prov_json(agent, Some(&sha256_hex(plan.as_bytes())), &run)
}

/// The files in the order of their names, and the table in them.
fn read_table<'a>(files: &[(&'a str, &[u8])], pol: &str) -> Result<(Table, Vec<Source<'a>>)> {
    let mut files = files.to_vec();
    crate::sortc::by(&mut files, |a, b| a.0.cmp(b.0));
    mzlab_core::pack::refuse_duplicates(files.iter().map(|f| f.0))?;
    let (mut texts, mut sources) = (Vec::new(), Vec::new());
    for (name, bytes) in files {
        let text: Cow<str> = String::from_utf8_lossy(bytes);
        let sha256 = sha256_hex(bytes);
        let head: String = text.chars().take(20000).collect();
        sources.push(Source {
            name,
            kind: detect(name, &head),
            sha256: sha256.clone(),
            bytes: bytes.len(),
        });
        texts.push(InFile {
            name: name.to_string(),
            text: text.into_owned(),
            sha256,
        });
    }
    let t = build(&texts, pol_of(pol), 0).map_err(refused)?;
    Ok((t, sources))
}

/// `lipid-amounts/1` of the table in `files` with the internal standards of `standards` (CSV), as JSON and as CSV.
pub fn lipids(files: &[(&str, &[u8])], pol: &str, standards: &[u8]) -> Result<(String, String)> {
    let (t, _) = read_table(files, pol)?;
    let a = super::lipid_amounts::amounts(&t, standards)?;
    Ok((a.json(&t), a.csv()))
}

/// The run folder of the table in `files` (`(name, bytes)`: the main table with its MS2, annotations, edges and network). `polarity`: `positive`, `negative` or
/// empty (what the files say). `err.run.input` when no file is a feature table.
pub fn run_folder(files: &[(&str, &[u8])], pol: &str, agent: &Agent) -> Result<Imported> {
    let (t, sources) = read_table(files, pol)?;
    let (names, twice) = sample_names(&t);
    let rows = in_id_order(&t);
    if rows.is_empty() || names.is_empty() {
        let what =
            "the table has no feature with an m/z and a retention time, or no column of areas";
        return Err(Error::new("err.run.input").with("detail", what));
    }
    let table = aligned(&rows, &names);
    let losses = loss::losses(&t, &table, twice);
    let head = report(&t, &sources, &names, &losses);
    let mut whole = Out::default();
    whole.raw(&head.0).raw(",\"rows\":[");
    for (r, f) in rows.iter().enumerate() {
        whole
            .raw(if r > 0 { ",{\"id\":" } else { "{\"id\":" })
            .int(r as i64 + 1)
            .raw(",\"external_id\":")
            .str(&f.id)
            .raw("}");
    }
    whole.raw("],\"table\":").raw(&table_json(&t)).raw("}\n");
    let origin = Origin {
        inputs: names.iter().map(|n| (n.clone(), String::new())).collect(),
        ..Origin::default()
    };
    let feat = write_table_like(&table, "", &origin);
    let whole = whole.0.into_bytes();
    let plan = plan(&sources);
    let made: [(&str, &str, &[u8]); 2] = [
        ("table", "import.mzfeat", &feat),
        ("report", "import.json", &whole),
    ];
    let prov = record(agent, &plan, &t, &sources, &made);
    let mut out = vec![
        ("plan.json", plan.into_bytes()),
        ("prov.json", prov.into_bytes()),
        ("samples.json", samples_text(&t, &names).into_bytes()),
    ];
    if let Some(list) = identities(&rows, polarity(&t)) {
        out.push(("import.identities.json", list.into_bytes()));
    }
    out.push(("import.mzfeat", feat));
    out.push(("import.json", whole));
    Ok(Imported {
        files: out,
        report: head.0 + "}\n",
    })
}

/// The route of the site and the app: `body` = the files packed as `zip::unpack` reads them; `op` `report` answers `flow-import/1` as text, `folder` the run
/// folder packed the same way, the body of `save` of the package; `lipids` and `lipids.csv` the amounts by class from the member `STANDARDS`; `study.*` is
/// `crate::study::route`, with its options in `pol`.
pub fn route(op: &str, pol: &str, body: &[u8]) -> Result<Vec<u8>> {
    let bad = |detail: String| Error::new("err.run.input").with("detail", detail);
    let mut files = mzlab_core::zip::unpack(body).map_err(bad)?;
    if let Some(op) = op.strip_prefix("study.") {
        let files: Vec<(&str, &[u8])> = files.iter().map(|f| (&f.0[..], f.1)).collect();
        return crate::study::route(op, pol, &files);
    }
    if let "lipids" | "lipids.csv" = op {
        let at = files.iter().position(|f| f.0 == STANDARDS);
        let standards = files.remove(at.ok_or_else(|| bad("no standards file".into()))?);
        let (json, csv) = lipids(&files, pol, standards.1)?;
        return Ok(if op == "lipids" { json } else { csv }.into_bytes());
    }
    let got = run_folder(&files, pol, &build_agent("mzLab", None))?;
    match op {
        "report" => Ok(got.report.into_bytes()),
        "folder" => {
            let files: Vec<(&str, &[u8])> = got.files.iter().map(|f| (f.0, &f.1[..])).collect();
            Ok(mzlab_core::zip::pack(&files))
        }
        _ => Err(bad(
            "the operation is report, folder, lipids or lipids.csv".into()
        )),
    }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
