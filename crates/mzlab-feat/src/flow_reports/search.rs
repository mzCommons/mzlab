//! A saved run searched again with another version of its spectral library (`library-revision/1`). The spectra, the parameters and the hits come from the
//! record of the run; only the new library is searched, with the matcher of the step (`mzlab_lib::flowmatch`), and `flow_reports::libraries` compares.
//! The archived hits are the baseline when this program would give them again: the same version, and the levels of the run come out the same from its
//! files. Otherwise the old library is searched too, and without it nothing is compared. No peak is integrated and nothing of the run is changed.

use std::collections::BTreeMap;

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::value_text;
use mzlab_core::json::Value;
use mzlab_lib::flowmatch::{match_text_set, query_id, read_spectra, MatchJob, Named};

use crate::flow_level::{level_text_with, Inputs, Params};

mod needs;
pub use needs::{needs_packed, raw_name};
mod side;
use side::{compounds, lost, put_back, rows, unbind, Side};

/// A saved run: its record, its attribution table and the files at hand (outputs and inputs), each found by its SHA-256.
pub struct Archive<'a> {
    pub prov: &'a Value,
    pub attrib: &'a Value,
    pub files: &'a [&'a [u8]],
    /// The MGF of the rows of the table (`rows_mgf`), read again from the indexes of the run: `table.match` keeps no spectra.
    pub rows: Option<&'a [u8]>,
}

fn word<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}
fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).map_or(&[], Value::arr)
}
fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}
fn object(items: Vec<(&str, Value)>) -> Value {
    Value::Obj(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn stopped(reason: &str) -> Value {
    object(vec![
        ("schema", text("library-revision/1")),
        ("status", text("unavailable")),
        ("reason", text(reason)),
    ])
}

/// A library search of the run: the instance and what it did.
pub struct Search<'a> {
    pub instance: &'a str,
    pub activity: &'a Value,
}

/// The library searches of the run that ended with hits, in the order of the record. The search of fragmentation trees reads another kind of library.
pub fn searches(prov: &Value) -> Vec<Search<'_>> {
    let all = prov.get("activity").map_or(&[][..], Value::entries);
    all.iter()
        .filter(|(_, a)| {
            let step = word(a, "step").split('@').next();
            matches!(step, Some("table.match" | "spectra.match"))
                && !word(a, "algorithm").starts_with("tree")
                && !list(a, "generated").is_empty()
        })
        .map(|(instance, activity)| Search { instance, activity })
        .collect()
}

impl Search<'_> {
    /// `table.match` reads its spectra from the indexes, so the archive has no file of them.
    pub fn from_rows(&self) -> bool {
        word(self.activity, "step").starts_with("table.match@")
    }

    /// The keys of the entities of the type `ty` it used, in the order of the plan.
    pub fn used<'p>(&'p self, prov: &'p Value, ty: &str) -> Vec<(&'p str, &'p Value)> {
        used(prov, self.activity)
            .filter(|(_, e)| word(e, "type") == ty)
            .collect()
    }
}

fn used<'a>(prov: &'a Value, activity: &'a Value) -> impl Iterator<Item = (&'a str, &'a Value)> {
    let entities = prov.get("entity");
    list(activity, "used")
        .iter()
        .filter_map(Value::str)
        .filter_map(move |k| Some((k, entities?.get(k)?)))
}

/// One key for the libraries of a search: the SHA-256 of the file, or of the list of them.
fn fingerprint(shas: &[String]) -> String {
    match shas {
        [one] => one.clone(),
        _ => sha256_hex(shas.join("\n").as_bytes()),
    }
}

/// The files at hand with their SHA-256.
struct Files<'a>(Vec<(String, &'a [u8])>);

impl<'a> Files<'a> {
    fn of(&self, entity: &Value) -> Option<&'a [u8]> {
        let sha = word(entity, "sha256");
        self.0.iter().find(|f| f.0 == sha).map(|f| f.1)
    }
}

/// What `annot.level` of the run read, with the place of the hits of the search in it. Without that step the levels are those of its default parameters.
struct Levels<'a> {
    params: Params,
    hits: Vec<&'a [u8]>,
    at: usize,
    formulas: Vec<&'a [u8]>,
    standards: Option<&'a [u8]>,
    spectra: Option<&'a [u8]>,
    /// The levels the run wrote.
    kept: Option<&'a [u8]>,
}

impl<'a> Levels<'a> {
    /// `None` when a file the step read is not at hand.
    fn read(prov: &Value, files: &Files<'a>, hits: (&str, &'a [u8])) -> Option<Levels<'a>> {
        let mut out = Levels {
            params: Params::from_params(&[]),
            hits: vec![hits.1],
            at: 0,
            formulas: Vec::new(),
            standards: None,
            spectra: None,
            kept: None,
        };
        let all = prov.get("activity").map_or(&[][..], Value::entries);
        let reads = |a: &Value| list(a, "used").iter().any(|k| k.str() == Some(hits.0));
        let level = |a: &Value| word(a, "step").starts_with("annot.level@");
        let Some((_, a)) = all.iter().find(|(_, a)| level(a) && reads(a)) else {
            return Some(out);
        };
        out.params = Params::from_params(a.get("params").map_or(&[], Value::entries));
        out.hits.clear();
        for (key, e) in used(prov, a) {
            let bytes = files.of(e)?;
            match word(e, "type") {
                "candidates" => {
                    if key == hits.0 {
                        out.at = out.hits.len();
                    }
                    out.hits.push(bytes);
                }
                "formulas" => out.formulas.push(bytes),
                "spectra" => out.spectra = Some(bytes),
                _ => out.standards = Some(bytes),
            }
        }
        let made = list(a, "generated").first().and_then(Value::str)?;
        out.kept = files.of(prov.get("entity")?.get(made)?);
        Some(out)
    }

    /// The `annot/1` with `hits` in the place of those of the run.
    fn with(&self, hits: &[u8]) -> Result<String> {
        let mut all = self.hits.clone();
        all[self.at] = hits;
        level_text_with(
            &self.params,
            &Inputs {
                hits: &all,
                formulas: &self.formulas,
                standards: self.standards,
                spectra: self.spectra,
            },
        )
    }
}

/// The spectra of each row, as one key: the reference ion and, for `table.match`, the other ions of its compound (`ROW@MZ:ROLE`).
fn sources(query: Named, rows: bool) -> Result<BTreeMap<String, String>> {
    let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (k, s) in read_spectra(query)?.iter().enumerate() {
        let id = query_id(k, s);
        let id = id.split('@').next().filter(|_| rows).unwrap_or(&id);
        let bytes = out.entry(id.to_string()).or_default();
        bytes.extend(s.prec.to_le_bytes());
        bytes.push(s.pol as u8);
        for v in s.mz.iter().chain(&s.it) {
            bytes.extend(v.to_le_bytes());
        }
    }
    let mut keys = BTreeMap::new();
    for (id, b) in out {
        keys.insert(id, sha256_hex(&b));
    }
    Ok(keys)
}

/// The search of the run on its spectra, with these libraries.
struct Again<'a> {
    job: MatchJob<'a>,
    query: Named<'a>,
}

impl Again<'_> {
    fn hits(&self, libraries: &[Named]) -> Result<String> {
        match_text_set(&self.job, self.query, libraries)
    }

    /// The hits when the list is long enough to hold every compound of `before` that still answers.
    fn long(&self, libraries: &[Named]) -> Result<String> {
        const LONG: f64 = 1000.0;
        let mut params = self.job.params.to_vec();
        for (k, v) in &mut params {
            if k == "top_n" {
                *v = Value::Num(LONG);
            }
        }
        let job = MatchJob {
            params: &params,
            ..self.job
        };
        match_text_set(&job, self.query, libraries)
    }
}

/// What the run says about the search to repeat; built only when nothing is missing.
struct Start<'a> {
    search: &'a Search<'a>,
    /// The hits the run wrote.
    kept: &'a str,
    query: Named<'a>,
    levels: Levels<'a>,
    /// The SHA-256 of the libraries searched, in their order.
    recorded: Vec<String>,
}

fn choose<'a>(
    found: &'a [Search<'a>],
    step: Option<&str>,
) -> std::result::Result<&'a Search<'a>, &'static str> {
    match (step, found) {
        (Some(id), all) => all
            .iter()
            .find(|s| s.instance == id)
            .ok_or("no_library_search"),
        (None, []) => Err("no_library_search"),
        (None, [one]) => Ok(one),
        (None, _) => Err("more_than_one_library_search"),
    }
}

impl<'a> Start<'a> {
    fn read(
        a: &'a Archive<'a>,
        files: &Files<'a>,
        search: &'a Search<'a>,
    ) -> std::result::Result<Start<'a>, &'static str> {
        let made = list(search.activity, "generated").first();
        let made = made.and_then(Value::str).unwrap_or("");
        let entity = a.prov.get("entity").and_then(|e| e.get(made));
        let kept = entity.and_then(|e| files.of(e));
        let kept = kept.ok_or("missing_archived_hits")?;
        let query: Named = if search.from_rows() {
            ("rows.mgf", a.rows.unwrap_or_default())
        } else {
            let e = search.used(a.prov, "spectra").first().map(|q| q.1);
            let bytes = e.and_then(|e| files.of(e)).unwrap_or_default();
            (e.map_or("", |e| word(e, "label")), bytes)
        };
        if query.1.is_empty() {
            return Err("missing_source_spectrum");
        }
        let levels = Levels::read(a.prov, files, (made, kept)).ok_or("missing_level_inputs")?;
        let libraries = search.used(a.prov, "library");
        Ok(Start {
            search,
            kept: std::str::from_utf8(kept).map_err(|_| "missing_archived_hits")?,
            query,
            levels,
            recorded: libraries
                .iter()
                .map(|l| word(l.1, "sha256").into())
                .collect(),
        })
    }

    fn again(&self) -> Again<'a> {
        let first = |k: &str| {
            word(self.search.activity, k)
                .split('@')
                .next()
                .unwrap_or("")
        };
        Again {
            job: MatchJob {
                step: first("step"),
                algorithm: Some(first("algorithm")).filter(|x| !x.is_empty()),
                params: self
                    .search
                    .activity
                    .get("params")
                    .map_or(&[], Value::entries),
            },
            query: self.query,
        }
    }

    fn side(&self, hits: &str, seen: &side::Found) -> Result<Side> {
        Side::new(hits, &self.levels.with(hits.as_bytes())?, seen)
    }

    /// What both searches share: the spectra, the matcher and its parameters.
    fn profile(&self) -> Value {
        let a = self.search.activity;
        let params = a.get("params").map_or(&[][..], Value::entries).to_vec();
        let matcher = format!(
            "{} {} mzLab {VERSION}",
            word(a, "step"),
            word(a, "algorithm")
        );
        object(vec![
            ("preprocessing", text(&sha256_hex(self.query.1))),
            ("identity", text(&matcher)),
            (
                "parameters",
                text(&sha256_hex(value_text(&Value::Obj(params)).as_bytes())),
            ),
        ])
    }
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn shas(files: &[Named]) -> Vec<String> {
    files.iter().map(|f| sha256_hex(f.1)).collect()
}

/// The comparison of the library of a run with `new`. `step`: the instance of the search when the run has more than one. `old`: the library of the run, needed
/// only when the archived hits cannot be the baseline.
pub fn revise(a: &Archive, step: Option<&str>, new: &[Named], old: &[Named]) -> Result<Value> {
    let found = searches(a.prov);
    let files = Files(a.files.iter().map(|b| (sha256_hex(b), *b)).collect());
    let start = match choose(&found, step).and_then(|s| Start::read(a, &files, s)) {
        Ok(start) => start,
        Err(reason) => return Ok(stopped(reason)),
    };
    if !old.is_empty() && shas(old) != start.recorded {
        return Ok(stopped("not_the_library_of_the_run"));
    }
    let annot = start.levels.with(start.kept.as_bytes())?;
    let same = start.levels.kept.is_none_or(|k| k == annot.as_bytes());
    let agent = a.prov.get("agent").map_or("", |g| word(g, "version"));
    let archived = same && agent == VERSION;
    if !archived && old.is_empty() {
        return Ok(stopped("baseline_not_verified"));
    }

    let again = start.again();
    let base = Side::new(start.kept, &annot, &side::Found::new())?;
    let searched = match archived {
        true => None,
        false => Some(start.side(&again.hits(old)?, &base.hits)?),
    };
    let before = searched.as_ref().unwrap_or(&base);
    let mut after = start.side(&again.hits(new)?, &before.hits)?;
    if lost(before, &after) {
        let long = compounds(&again.long(new)?, &before.hits)?;
        put_back(before, &mut after, &long);
    }

    let from = sources(start.query, start.search.from_rows())?;
    let mut left = rows(a.attrib, before, &from, None)?;
    if let Some(b) = &searched {
        unbind(&mut left, a.attrib, b, &base);
    }
    let right = rows(a.attrib, &after, &from, Some(before))?;
    let how = if archived { "archived" } else { "searched" };
    report(a, &start, how, (left, right), new)
}

/// The two sides through `flow_reports::libraries`, with where they come from.
fn report(
    a: &Archive,
    start: &Start,
    baseline: &str,
    (left, right): (Value, Value),
    new: &[Named],
) -> Result<Value> {
    let prints = (fingerprint(&start.recorded), fingerprint(&shas(new)));
    let side = |print: &str, rows: Value| {
        object(vec![
            ("fingerprint", text(print)),
            ("profile", start.profile()),
            ("rows", rows),
        ])
    };
    let sources = object(vec![
        ("library_before", text(&prints.0)),
        ("library_after", text(&prints.1)),
    ]);
    let settings = object(vec![
        ("sources", sources),
        ("before", side(&prints.0, left)),
        ("after", side(&prints.1, right)),
    ]);
    let mut doc = super::libraries::evaluate(a.attrib, &settings)?;
    if let Value::Obj(o) = &mut doc {
        let archive = sha256_hex(value_text(a.prov).as_bytes());
        let search = object(vec![
            ("instance", text(start.search.instance)),
            ("baseline", text(baseline)),
            ("program", text(VERSION)),
            ("archive", text(&archive)),
        ]);
        o.push(("search".into(), search));
    }
    Ok(doc)
}

/// The same comparison from one packed buffer (`mzlab_core::zip::pack`), for the site and the app: `prov.json`, `attrib.json`, the files of the run `run/...`, the
/// libraries `new/NAME` and `old/NAME`, and when needed `rows.mgf` and `step` (its text is the instance).
pub fn revise_packed(body: &[u8]) -> Result<String> {
    let bad = || Error::new("err.flow.json");
    let all = mzlab_core::zip::unpack(body).map_err(|_| bad())?;
    let one = |name: &str| all.iter().find(|f| f.0 == name).map(|f| f.1);
    let named = |dir: &str| -> Vec<Named> {
        let of = all
            .iter()
            .filter_map(|f| Some((f.0.strip_prefix(dir)?, f.1)));
        of.collect()
    };
    let read = |name: &str| mzlab_core::json::parse(one(name).ok_or_else(bad)?);
    let (prov, attrib) = (read("prov.json")?, read("attrib.json")?);
    let files: Vec<&[u8]> = named("run/").into_iter().map(|f| f.1).collect();
    let step = one("step").map(std::str::from_utf8).transpose();
    let new = named("new/");
    if new.is_empty() {
        return Err(bad());
    }
    let archive = Archive {
        prov: &prov,
        attrib: &attrib,
        files: &files,
        rows: one("rows.mgf"),
    };
    let doc = revise(&archive, step.map_err(|_| bad())?, &new, &named("old/"))?;
    Ok(value_text(&doc))
}

#[cfg(test)]
mod tests;
