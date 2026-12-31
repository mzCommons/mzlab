//! `flowpkg/1`: one Flow result as one ZIP that opens again with its keys and decisions (docs/agenti/flow-package.md). The caller gives the texts and the
//! tables of a run; the raw files are never inside, only their names and SHA-256, so the saved data open without them and only the traces need them.
//! The same members give the same bytes. The long CSV/TSV of the attribution table are in `long`.

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::zip::{unzip, zip_deflated};

pub mod folder;
pub mod long;

pub const SCHEMA: &str = "flowpkg/1";
pub const INFO: &str = "flowpkg-info/1";
const MANIFEST: &str = "manifest.json";

/// What a member is. The first four are one file each; the others are as many as the run has, each with its own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The resolved plan as it was run (`mzflow/2`).
    Plan,
    /// The record of the run (`prov/1`).
    Prov,
    /// The report of the run (`run-report/2`).
    Report,
    /// The roles and times of the files (`samples/1`).
    Samples,
    /// A feature table (`.mzfeat`), byte for byte.
    Table,
    /// The attribution table of the feature table with the same stem (`attrib/1`: key map, evidence, decisions).
    Attrib,
    /// The user's free tags on the rows of the feature table with the same stem (`tags/1`).
    Tags,
    /// What SIRIUS and GNPS2 say of the rows of the feature table with the same stem (`candidates/1` of `table attrib --return`).
    Hits,
    /// The registry of the transformation products.
    Tp,
    /// Any other output of the run (spectra, library matches).
    Output,
}

const ROLES: [(Role, &str); 10] = [
    (Role::Plan, "plan"),
    (Role::Prov, "prov"),
    (Role::Report, "report"),
    (Role::Samples, "samples"),
    (Role::Table, "table"),
    (Role::Attrib, "attrib"),
    (Role::Tags, "tags"),
    (Role::Hits, "hits"),
    (Role::Tp, "tp"),
    (Role::Output, "output"),
];

impl Role {
    pub fn word(self) -> &'static str {
        ROLES.iter().find(|r| r.0 == self).map_or("", |r| r.1)
    }

    /// Where a member of this role lies in the package.
    fn path(self, name: &str) -> String {
        match self {
            Role::Plan | Role::Prov | Role::Report | Role::Samples => {
                format!("{}.json", self.word())
            }
            Role::Table => format!("tables/{name}"),
            Role::Attrib => format!("attrib/{name}"),
            Role::Tags => format!("tags/{name}"),
            Role::Hits => format!("hits/{name}"),
            Role::Tp => format!("tp/{name}"),
            Role::Output => format!("outputs/{name}"),
        }
    }

    /// The key and the word that name the format of a JSON member; `None` for a member that is kept without being read.
    fn format(self) -> Option<(&'static str, &'static str)> {
        match self {
            Role::Plan => Some(("format", "mzflow/2")),
            Role::Prov => Some(("schema", "prov/1")),
            Role::Report => Some(("schema", "run-report/2")),
            Role::Samples => Some(("schema", "samples/1")),
            Role::Attrib => Some(("schema", "attrib/1")),
            Role::Tags => Some(("schema", "tags/1")),
            Role::Hits => Some(("format", "candidates/1")),
            Role::Table | Role::Tp | Role::Output => None,
        }
    }
}

/// One member: `name` is the plain file name (not used for the four roles that are one file).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub role: Role,
    pub name: String,
    pub bytes: Vec<u8>,
}

impl Part {
    /// The member that lies at `path`; `err.pack.path` for a place no role has.
    pub fn at(path: &str, bytes: Vec<u8>) -> Result<Part> {
        let name = path.rsplit('/').next().unwrap_or(path);
        ROLES
            .iter()
            .find(|r| r.0.path(name) == path)
            .map(|r| Part {
                role: r.0,
                name: name.to_string(),
                bytes,
            })
            .ok_or_else(|| Error::new("err.pack.path").with("path", path))
    }

    pub fn path(&self) -> String {
        self.role.path(&self.name)
    }
}

/// An input of the run, named and fingerprinted by the plan or the record; `scan` when it holds scans, so the traces need it.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub name: String,
    pub bytes: Option<u64>,
    pub sha256: String,
    pub scan: bool,
}

/// A package that was read and checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub parts: Vec<Part>,
    pub inputs: Vec<Input>,
}

fn unreadable(detail: impl ToString) -> Error {
    Error::new("err.pack.flowRead").with("detail", detail)
}

fn missing(role: Role) -> Error {
    Error::new("err.pack.flowMissing").with("role", role.word())
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(a, _)| a)
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::str).unwrap_or("")
}

/// The JSON of a member, whose format word must be the one of its role.
fn document(p: &Part) -> Result<Option<Value>> {
    let Some((key, word)) = p.role.format() else {
        return Ok(None);
    };
    match parse(&p.bytes) {
        Ok(v) if field(&v, key) == word => Ok(Some(v)),
        _ => Err(Error::new("err.pack.flowMember")
            .with("path", p.path())
            .with("format", word)),
    }
}

/// Every decision names a row of the key map of its own document: a decision without its row would be lost without a word.
fn decisions_have_rows(doc: &Value, path: &str) -> Result<()> {
    let list = |part: &str, key: &str| -> &[Value] {
        doc.get(part)
            .and_then(|x| x.get(key))
            .map_or(&[][..], Value::arr)
    };
    let rows = list("keys", "rows");
    // a run holds few decisions: a scan of the rows for each costs less code than a set
    let lost = |d: &&Value| {
        !rows
            .iter()
            .any(|r| field(r, "row_uid") == field(d, "row_uid"))
    };
    match list("decisions", "decisions").iter().find(lost) {
        Some(d) => Err(Error::new("err.pack.flowDecision")
            .with("path", path)
            .with("row_uid", field(d, "row_uid"))),
        None => Ok(()),
    }
}

/// The scan files and the other inputs of the run: `file:NAME` entities of the record.
fn inputs_of(prov: &Value) -> Vec<Input> {
    let mut out: Vec<Input> = prov
        .get("entity")
        .map_or(&[][..], Value::entries)
        .iter()
        .filter_map(|(k, e)| {
            Some(Input {
                name: k.strip_prefix("file:")?.to_string(),
                bytes: e.get("bytes").and_then(Value::f64).map(|b| b as u64),
                sha256: field(e, "sha256").to_string(),
                scan: matches!(field(e, "type"), "raw" | "mzml" | "mzidx"),
            })
        })
        .collect();
    mzlab_core::sortc::slice_by(&mut out, |a, b| a.name.cmp(&b.name));
    out
}

/// The checks of a package, the same when it is written and when it is read; the answer is the inputs of the run.
fn check(parts: &[Part]) -> Result<Vec<Input>> {
    let paths: Vec<String> = parts.iter().map(Part::path).collect();
    for path in &paths {
        if !mzlab_core::pack::safe_path(path) {
            return Err(Error::new("err.pack.path").with("path", path));
        }
    }
    mzlab_core::pack::refuse_duplicates(paths.iter().map(String::as_str))?;
    let one = |role: Role| {
        parts
            .iter()
            .find(|p| p.role == role)
            .ok_or_else(|| missing(role))
    };
    let (plan, _, _) = (one(Role::Plan)?, one(Role::Prov)?, one(Role::Table)?);
    let mut inputs = Vec::new();
    for (p, path) in parts.iter().zip(&paths) {
        let Some(doc) = document(p)? else { continue };
        match p.role {
            Role::Prov => {
                if field(&doc, "plan_sha256") != sha256_hex(&plan.bytes) {
                    return Err(Error::new("err.pack.flowPlan"));
                }
                inputs = inputs_of(&doc);
            }
            Role::Attrib | Role::Tags | Role::Hits => {
                let table = |t: &&Part| t.role == Role::Table && stem(&t.name) == stem(&p.name);
                parts
                    .iter()
                    .find(table)
                    .ok_or_else(|| missing(Role::Table))?;
                if p.role == Role::Attrib {
                    decisions_have_rows(&doc, path)?;
                }
            }
            _ => {}
        }
    }
    Ok(inputs)
}

fn files_json(o: &mut Out, parts: &[Part]) {
    o.raw("[");
    for (i, p) in parts.iter().enumerate() {
        o.raw(if i > 0 { ",{\"path\":" } else { "{\"path\":" })
            .str(&p.path())
            .raw(",\"role\":")
            .str(p.role.word())
            .raw(",\"bytes\":")
            .int(p.bytes.len() as i64)
            .raw(",\"sha256\":")
            .str(&sha256_hex(&p.bytes))
            .raw("}");
    }
    o.raw("]");
}

fn input_json(o: &mut Out, i: &Input) {
    o.raw("{\"name\":").str(&i.name).raw(",\"bytes\":");
    match i.bytes {
        Some(b) => o.int(b as i64),
        None => o.raw("null"),
    };
    o.raw(",\"sha256\":")
        .str(&i.sha256)
        .raw(",\"scan\":")
        .raw(if i.scan { "true" } else { "false" });
}

fn manifest(parts: &[Part], inputs: &[Input]) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"flowpkg/1\",\"tool\":{\"name\":\"mzlab\",\"version\":")
        .str(env!("CARGO_PKG_VERSION"))
        .raw("},\"files\":");
    files_json(&mut o, parts);
    o.raw(",\"inputs\":[");
    for (k, i) in inputs.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        input_json(&mut o, i);
        o.raw("}");
    }
    o.raw("]}\n");
    o.0
}

/// The package of `parts`, in the order of their paths after the manifest. Needs a plan, its record and a table; refuses what would not open again.
pub fn write(mut parts: Vec<Part>) -> Result<Vec<u8>> {
    mzlab_core::sortc::slice_by(&mut parts, |a, b| a.path().cmp(&b.path()));
    let inputs = check(&parts)?;
    let head = manifest(&parts, &inputs);
    let paths: Vec<String> = parts.iter().map(Part::path).collect();
    let mut files: Vec<(&str, &[u8])> = vec![(MANIFEST, head.as_bytes())];
    files.extend(
        paths
            .iter()
            .map(String::as_str)
            .zip(parts.iter().map(|p| p.bytes.as_slice())),
    );
    zip_deflated(&files).map_err(|e| Error::new("err.run.output").with("detail", e))
}

/// Reads a package, its members stored (older releases) or deflated: every member must be listed with its SHA-256 and pass the checks of `write`. A later format is `error.newerFormat`.
pub fn read(zip: &[u8]) -> Result<Package> {
    let mut files = unzip(zip).map_err(unreadable)?;
    let at = files
        .iter()
        .position(|f| f.0 == MANIFEST)
        .ok_or_else(|| unreadable("no manifest.json"))?;
    let head = parse(&files.remove(at).1).map_err(|_| unreadable("manifest.json is not JSON"))?;
    match field(&head, "schema") {
        SCHEMA => {}
        s if s.starts_with("flowpkg/") => {
            return Err(Error::new("error.newerFormat").with("version", s));
        }
        _ => return Err(unreadable("manifest.json is not flowpkg/1")),
    }
    let mut parts = Vec::with_capacity(files.len());
    for f in head.get("files").map_or(&[][..], Value::arr) {
        let path = field(f, "path");
        let damaged = || Error::new("err.pack.flowHash").with("path", path);
        let k = files.iter().position(|x| x.0 == path).ok_or_else(damaged)?;
        let bytes = files.swap_remove(k).1;
        if sha256_hex(&bytes) != field(f, "sha256") {
            return Err(damaged());
        }
        let part = Part::at(path, bytes)?;
        if part.role.word() != field(f, "role") {
            return Err(unreadable(format!("{path} is not where its role lies")));
        }
        parts.push(part);
    }
    if let Some((path, _)) = files.first() {
        return Err(unreadable(format!("{path} is not listed")));
    }
    let inputs = check(&parts)?;
    Ok(Package { parts, inputs })
}

impl Package {
    /// `flowpkg-info/1`: the members, the decisions held and each input with whether one of the files at hand (`have`: their SHA-256) is it. `traces` is
    /// `all`, `some` or `none` of the scan files; everything else of the package opens in any case.
    pub fn info(&self, have: &[String]) -> String {
        let linked = |i: &Input| have.contains(&i.sha256);
        let scans = self.inputs.iter().filter(|i| i.scan);
        let (n, found) = (scans.clone().count(), scans.filter(|i| linked(i)).count());
        let decisions: usize = self
            .parts
            .iter()
            .filter(|p| p.role == Role::Attrib)
            .filter_map(|p| parse(&p.bytes).ok())
            .map(|d| {
                let held = d.get("decisions").and_then(|x| x.get("decisions"));
                held.map_or(0, |l| l.arr().len())
            })
            .sum();
        let mut o = Out::default();
        o.raw("{\"schema\":").str(INFO).raw(",\"files\":");
        files_json(&mut o, &self.parts);
        o.raw(",\"decisions\":")
            .int(decisions as i64)
            .raw(",\"inputs\":[");
        for (k, i) in self.inputs.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" });
            input_json(&mut o, i);
            o.raw(",\"linked\":")
                .raw(if linked(i) { "true}" } else { "false}" });
        }
        o.raw("],\"traces\":").str(match found {
            0 => "none",
            f if f == n => "all",
            _ => "some",
        });
        folder::shown(&self.parts, &mut o);
        o.raw("}\n");
        o.0
    }
}

/// The one route of the site and the app. `write`: `body` = the members packed as in `zip::unpack`, named by their path; answers the package. `read`: `body` =
/// a package; answers its members packed. `info`: `body` = a package, `params` `{"have":[sha256]}`; answers `flowpkg-info/1`. `long`: `body` = an `attrib/1`,
/// `params` `{"kind":...,"tab":bool}`; answers the CSV or TSV. `results`: `body` = the table, the samples, the documents of the run and `request.json`, packed;
/// answers the results table (`flow-results/1`). A run folder is packed by `folder::save`, which needs the table engine (`native`).
pub fn route(op: &str, params: &str, body: &[u8]) -> Result<Vec<u8>> {
    let bad = |detail: &str| Error::new("err.run.input").with("detail", detail);
    let p = parse(params.as_bytes()).map_err(|_| bad("the parameters are not JSON"))?;
    match op {
        "write" => {
            let files = mzlab_core::zip::unpack(body).map_err(unreadable)?;
            let parts: Result<Vec<Part>> = files
                .into_iter()
                .map(|(path, b)| Part::at(path, b.to_vec()))
                .collect();
            write(parts?)
        }
        "read" => {
            let got = read(body)?;
            let paths: Vec<String> = got.parts.iter().map(Part::path).collect();
            let files: Vec<(&str, &[u8])> = paths
                .iter()
                .map(String::as_str)
                .zip(got.parts.iter().map(|x| x.bytes.as_slice()))
                .collect();
            Ok(mzlab_core::zip::pack(&files))
        }
        "info" => {
            let have: Vec<String> = p
                .get("have")
                .map_or(&[][..], Value::arr)
                .iter()
                .filter_map(|x| x.str().map(String::from))
                .collect();
            Ok(read(body)?.info(&have).into_bytes())
        }
        "long" => {
            let tab = p.get("tab").and_then(Value::bool).unwrap_or(false);
            long::write(body, field(&p, "kind"), tab).map(String::into_bytes)
        }
        "results" => results(body),
        "sweep" => {
            let text = std::str::from_utf8(body).map_err(|_| Error::new("err.flow.json"))?;
            let made = mzlab_feat::flow_sweep::from_page(text)?;
            let mut files = vec![("sweep.json", made.json.as_bytes())];
            files.extend(made.files.iter().map(|(p, t)| (p.as_str(), t.as_bytes())));
            Ok(mzlab_core::zip::pack(&files))
        }
        _ => Err(bad(
            "the operation is write, read, info, long, results or sweep",
        )),
    }
}

/// `results`: the table of the results of a run as a file (`mzlab_feat::flow_results`, `flow results`). `body` = the packed `table.mzfeat`, `samples.json`,
/// `parent.json` (when there is a molecule), `request.json` (`{"format":"csv"|"xlsx"|"ids","filter":..,"ids":..,"left_out":..}`) and the outputs of the steps.
fn results(body: &[u8]) -> Result<Vec<u8>> {
    use mzlab_feat::flow_results::{build, Inputs};
    let files = mzlab_core::zip::unpack(body).map_err(unreadable)?;
    let member = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1);
    let text = |name: &str| std::str::from_utf8(member(name).unwrap_or(&[])).unwrap_or("");
    let table = member("table.mzfeat").ok_or_else(|| missing(Role::Table))?;
    let samples = mzlab_feat::samples::from_json(text("samples.json").as_bytes())?;
    let request = text("request.json");
    let format = parse(request.as_bytes())
        .ok()
        .and_then(|v| v.get("format").and_then(Value::str).map(String::from))
        .unwrap_or_default();
    let docs: Vec<(&str, &str)> = files
        .iter()
        .filter(|f| {
            !matches!(
                f.0,
                "table.mzfeat" | "samples.json" | "parent.json" | "request.json"
            )
        })
        .filter_map(|f| Some((f.0, std::str::from_utf8(f.1).ok()?)))
        .collect();
    let input = Inputs {
        table,
        samples: &samples,
        parent: text("parent.json"),
        files: &docs,
    };
    build(&input, request, &format)
}

/// `route` where the table engine is in the same program: also `save` (`body` = the packed files of a run folder; answers the package).
#[cfg(feature = "table")]
pub fn native(op: &str, params: &str, body: &[u8]) -> Result<Vec<u8>> {
    if op != "save" {
        return route(op, params, body);
    }
    folder::save(body, &mut |table, samples, request| {
        let samples = samples.ok_or_else(|| missing(Role::Samples))?;
        crate::run::table::core::attrib_json(
            &mut table.to_vec(),
            table.len() as u64,
            samples,
            request,
        )
    })
}

#[cfg(test)]
#[path = "flowpkg/tests.rs"]
mod tests;
