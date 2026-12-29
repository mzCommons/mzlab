//! A run folder and its package: which files of a run go into a `flowpkg/1`, and the run folder a package gives back. One rule for `flow save` and `flow open`,
//! the page and the app; the caller reads the files and builds the attribution table (in the browser that engine is another `.wasm`).

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, write_value, Out, Value};

use super::{field, stem, write, Package, Part, Role};

/// Scans and what is made again from them: big, and of no use without the raw files.
const NOT_KEPT: [&str; 4] = ["raw", "mzml", "mzidx", "peaks"];

/// What is kept as it is beside a table, and the end of its name in the run folder.
const BESIDE: [(Role, &str); 2] = [(Role::Tags, ".tags.json"), (Role::Hits, ".hits.json")];

/// The files of a run folder, by name; `../NAME` is a file beside the folder.
pub trait Files {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>>;
    /// The file as an error or a note names it.
    fn show(&self, name: &str) -> String {
        name.to_string()
    }
}

/// `(table, samples/1 text, request)` to the `attrib/1` text (`attrib_json` of the table engine). Without samples the builder proposes them or refuses.
pub type Build<'a> = dyn FnMut(&[u8], Option<&str>, &str) -> Result<String> + 'a;

fn text(b: Vec<u8>) -> Result<String> {
    String::from_utf8(b).map_err(|_| Error::new("err.attrib.read"))
}

fn part(role: Role, name: &str, bytes: Vec<u8>) -> Part {
    Part {
        role,
        name: name.to_string(),
        bytes,
    }
}

/// The input of the run of this type, in the folder or beside it, if the record has its SHA-256: its name and its bytes.
fn input<'a>(dir: &dyn Files, prov: &'a Value, kind: &str) -> Result<Option<(&'a str, Vec<u8>)>> {
    let entities = prov.get("entity").map_or(&[][..], Value::entries);
    for (key, e) in entities {
        let Some(name) = key
            .strip_prefix("file:")
            .filter(|n| field(e, "type") == kind && mzlab_core::pack::safe_path(n))
        else {
            continue;
        };
        for at in [name.to_string(), format!("../{name}")] {
            let same = |b: &Vec<u8>| sha256_hex(b) == field(e, "sha256");
            if let Some(b) = dir.read(&at)?.filter(same) {
                return Ok(Some((name, b)));
            }
        }
    }
    Ok(None)
}

/// The `samples/1` of the run: `samples.json` in the folder, else the one the record names.
fn samples(dir: &dyn Files, prov: &Value) -> Result<Option<Vec<u8>>> {
    match dir.read("samples.json")? {
        Some(b) => Ok(Some(b)),
        None => Ok(input(dir, prov, "samples")?.map(|f| f.1)),
    }
}

/// The tables the record names, in its order, and the one to show: `final_table` of the plan, else the last one.
pub fn tables<'a>(plan: &Value, prov: &'a Value) -> (Vec<&'a str>, Option<&'a str>) {
    let marked = plan.get("final_table").and_then(Value::str);
    let (mut all, mut last) = (Vec::new(), None);
    for (key, e) in prov.get("entity").map_or(&[][..], Value::entries) {
        let name = field(e, "label");
        // `tp.filter` calls its JSON marks a table, and the table of `tp.link` has the kind `tp`: what opens as a feature table is told by its extension
        let table = matches!(field(e, "type"), "table" | "tp") && name.ends_with(".mzfeat");
        if key.starts_with("file:") || !table {
            continue;
        }
        all.push(name);
        let mark = key.split('.').next() == marked;
        if mark || !matches!(last, Some((_, true))) {
            last = Some((name, mark));
        }
    }
    (all, last.map(|l| l.0))
}

/// The decisions the engine set aside: made on another evidence of their rows.
fn set_aside(doc: &str) -> usize {
    let v = parse(doc.as_bytes()).ok();
    let notices = v.as_ref().and_then(|v| v.get("notices"));
    let code = |n: &&Value| field(n, "code") == "decision.dropped";
    notices.map_or(0, |n| n.arr().iter().filter(code).count())
}

/// The text of `annot.level` when the run has one: the names and levels of the rows of its last table.
fn annotation(parts: &[Part]) -> Option<&str> {
    let is = |p: &&Part| {
        let named = |v: Value| field(&v, "format") == "annot/1";
        p.role == Role::Output && p.name.ends_with(".json") && parse(&p.bytes).is_ok_and(named)
    };
    let mut found = parts.iter().filter(is);
    let one = found.next().filter(|_| found.next().is_none())?;
    std::str::from_utf8(&one.bytes).ok()
}

/// The `attrib/1` of a table, built from the decisions and the identities kept beside it and from what the identification steps say.
fn attribution(
    dir: &dyn Files,
    table: &Part,
    samples: Option<&str>,
    annot: Option<&str>,
    build: &mut Build,
    notes: &mut Vec<String>,
) -> Result<Part> {
    let stem = stem(&table.name);
    let held = dir.read(&format!("{stem}.attrib.json"))?;
    let decisions = held.map_or(Ok(String::new()), text)?;
    let identities = match dir.read(&format!("{stem}.identities.json"))? {
        Some(b) => Some(parse(&b).map_err(|_| Error::new("err.attrib.read"))?),
        None => None,
    };
    let mut make = |annot: &str| {
        let mut req = Out::default();
        req.raw("{\"op\":\"build\",\"decisions\":").str(&decisions);
        if let Some(list) = &identities {
            write_value(req.raw(",\"identities\":"), list);
        }
        if !annot.is_empty() {
            req.raw(",\"annot\":").str(annot);
        }
        req.raw("}");
        build(&table.bytes, samples, &req.0)
    };
    let mut doc = make(annot.unwrap_or(""))?;
    let mut aside = set_aside(&doc);
    // decisions made without the names of the run belong to the table without them
    if aside > 0 && annot.is_some() {
        let plain = make("")?;
        let fewer = set_aside(&plain);
        if fewer < aside {
            (doc, aside) = (plain, fewer);
        }
    }
    if aside > 0 {
        notes.push(format!(
            "left out: {aside} decision(s) of {}, made on another evidence of their rows",
            table.name
        ));
    }
    let name = format!("{stem}.json");
    Ok(part(Role::Attrib, &name, doc.into_bytes()))
}

/// The members of a run folder, and the outputs of the run that stay out with the reason. `given`: the samples of the user, instead of those of the folder.
pub fn gather(
    dir: &dyn Files,
    given: Option<Vec<u8>>,
    build: &mut Build,
) -> Result<(Vec<Part>, Vec<String>)> {
    let need = |name: &str| {
        let missing = || Error::new("err.cli.file").with("path", dir.show(name));
        dir.read(name)?.ok_or_else(missing)
    };
    let (plan, prov) = (need("plan.json")?, need("prov.json")?);
    let json = |b: &[u8]| parse(b).map_err(|_| Error::new("err.flow.json"));
    let (plan_doc, doc) = (json(&plan)?, json(&prov)?);
    let mut notes = Vec::new();
    let mut parts = vec![part(Role::Plan, "", plan), part(Role::Prov, "", prov)];
    if let Some(b) = dir.read("report.json")? {
        parts.push(part(Role::Report, "", b));
    }
    let samples = match given {
        Some(b) => Some(b),
        None => samples(dir, &doc)?,
    };
    let (all, last) = tables(&plan_doc, &doc);
    for (key, e) in doc.get("entity").map_or(&[][..], Value::entries) {
        let (name, kind) = (field(e, "label"), field(e, "type"));
        if key.starts_with("file:") || NOT_KEPT.contains(&kind) {
            continue;
        }
        let plain = mzlab_core::pack::safe_path(name) && !name.contains('/');
        let bytes = if plain { dir.read(name)? } else { None };
        let Some(bytes) = bytes else {
            notes.push(format!(
                "left out: {name} ({key}) is not a file of the run folder"
            ));
            continue;
        };
        if sha256_hex(&bytes) != field(e, "sha256") {
            return Err(Error::new("err.pack.flowChanged").with("path", dir.show(name)));
        }
        let role = if all.contains(&name) {
            Role::Table
        } else {
            Role::Output
        };
        parts.push(part(role, name, bytes));
    }
    // the molecule of a search for products: the tables have only its formula
    let taken = |name: &str| parts.iter().any(|p| p.name == name);
    let own = |f: &(&str, Vec<u8>)| !f.0.contains('/') && !taken(f.0);
    if let Some((name, b)) = input(dir, &doc, "structure")?.filter(own) {
        parts.push(part(Role::Output, name, b));
    }
    let list = match &samples {
        Some(b) => Some(text(b.clone())?),
        None => None,
    };
    let mut beside = Vec::new();
    for t in parts.iter().filter(|t| t.role == Role::Table) {
        let has = |end: &str| {
            let found = dir.read(&format!("{}{end}", stem(&t.name)))?;
            Ok::<bool, Error>(found.is_some())
        };
        let shown = last == Some(t.name.as_str());
        if shown || has(".attrib.json")? || has(".identities.json")? {
            let annot = annotation(&parts).filter(|_| shown);
            let doc = attribution(dir, t, list.as_deref(), annot, build, &mut notes)?;
            beside.push(doc);
        }
        for (role, end) in BESIDE {
            if let Some(b) = dir.read(&format!("{}{end}", stem(&t.name)))? {
                beside.push(part(role, &format!("{}.json", stem(&t.name)), b));
            }
        }
    }
    parts.extend(beside);
    match samples {
        Some(b) => parts.push(part(Role::Samples, "", b)),
        None => notes.push("no samples/1 of the run found: give it with --samples".into()),
    }
    Ok((parts, notes))
}

struct Packed<'a>(Vec<(&'a str, &'a [u8])>);

impl Files for Packed<'_> {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let found = self.0.iter().find(|f| f.0 == name);
        Ok(found.map(|f| f.1.to_vec()))
    }
}

/// `save` of the page and the app: the files of a run folder packed as in `zip::unpack` (`../samples.json` for the samples beside it) to the package.
pub fn save(body: &[u8], build: &mut Build) -> Result<Vec<u8>> {
    let files = mzlab_core::zip::unpack(body).map_err(super::unreadable)?;
    write(gather(&Packed(files), None, build)?.0)
}

/// The names and bytes of the run folder of a package. The attribution table is given back as what it was made from: its decisions and its identities.
pub fn unfold(got: &Package) -> Result<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for p in &got.parts {
        let stem = p.name.trim_end_matches(".json");
        if let Some((_, end)) = BESIDE.iter().find(|b| b.0 == p.role) {
            out.push((format!("{stem}{end}"), p.bytes.clone()));
            continue;
        }
        if p.role != Role::Attrib {
            let path = p.path();
            let name = path.rsplit('/').next().unwrap_or(&path);
            out.push((name.to_string(), p.bytes.clone()));
            continue;
        }
        let doc = parse(&p.bytes).map_err(|_| Error::new("err.attrib.read"))?;
        let made = |d: &&Value| {
            d.get("decisions")
                .is_some_and(|list| !list.arr().is_empty())
        };
        if let Some(d) = doc.get("decisions").filter(made) {
            let mut o = Out::default();
            write_value(&mut o, d);
            out.push((format!("{stem}.attrib.json"), (o.0 + "\n").into_bytes()));
        }
        if let Some(list) = identities(&doc) {
            out.push((format!("{stem}.identities.json"), list.into_bytes()));
        }
    }
    let names = out.iter().map(|f| f.0.as_str());
    mzlab_core::pack::refuse_duplicates(names)?;
    Ok(out)
}

/// The rows somebody identified, as the list `table attrib --identities` reads; `None` when there is none. A row with rivals has them from the `annot/1` of the
/// run, which is a member of its own and names the row again.
fn identities(doc: &Value) -> Option<String> {
    let list = |v: &Value, k: &str| v.get(k).is_some_and(|a| !a.arr().is_empty());
    let rivals: Vec<Option<f64>> = doc
        .get("evidence")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter(|e| list(e, "rivals"))
        .map(|e| e.get("id").and_then(Value::f64))
        .collect();
    let known = |r: &&Value| {
        let named = !matches!(field(r, "name"), "" | "Unknown");
        let more = named || list(r, "alternatives");
        let said = more || !field(r, "level").is_empty() || !field(r, "polarity").is_empty();
        said && !rivals.contains(&r.get("id").and_then(Value::f64))
    };
    let rows = doc.get("rows").map_or(&[][..], Value::arr);
    let mut o = Out::default();
    for (n, r) in rows.iter().filter(known).enumerate() {
        o.raw(if n > 0 { ",{\"id\":" } else { "[{\"id\":" });
        write_value(&mut o, r.get("id")?);
        for key in ["level", "name", "polarity"] {
            let word = field(r, key);
            // the engine writes Unknown for a row without a name
            let word = if word == "Unknown" { "" } else { word };
            o.raw(",").str(key).raw(":").str(word);
        }
        write_value(o.raw(",\"alternatives\":"), r.get("alternatives")?);
        o.raw("}");
    }
    (!o.0.is_empty()).then(|| o.0 + "]\n")
}

/// What a reader opens first: the path of the attribution table of the final table, and the first step of the run that failed (`null` for none).
pub(super) fn shown(parts: &[Part], o: &mut Out) {
    let doc = |role: Role| {
        let p = parts.iter().find(|p| p.role == role)?;
        parse(&p.bytes).ok()
    };
    let last = doc(Role::Plan)
        .zip(doc(Role::Prov))
        .and_then(|(plan, prov)| tables(&plan, &prov).1.map(stem).map(String::from));
    let path = last.map(|s| Role::Attrib.path(&format!("{s}.json")));
    o.raw(",\"shown\":");
    match path.filter(|p| parts.iter().any(|x| x.path() == *p)) {
        Some(p) => o.str(&p),
        None => o.raw("null"),
    };
    let report = doc(Role::Report);
    let steps = report.as_ref().and_then(|r| r.get("steps"));
    let failed = |s: &&Value| field(s, "status") == "error";
    o.raw(",\"problem\":");
    match steps.and_then(|s| s.arr().iter().find(failed)) {
        Some(s) => {
            o.raw("{\"instance\":").str(field(s, "instance"));
            o.raw(",\"error_key\":").str(field(s, "error_key")).raw("}")
        }
        None => o.raw("null"),
    };
}
