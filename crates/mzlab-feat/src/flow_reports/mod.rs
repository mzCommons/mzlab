//! Readiness and evidence for opt-in reports. No inference from area alone.
//! Engines consume this contract separately from report/2 and run-report/2.
//! Maps and sets are filled with `extend` or `insert`: `collect` puts a copy of the std sort in the .wasm for every type.
mod emerging_isotopes;
mod emerging_map;
mod emerging_spectra;
mod follow_list;
mod input;
mod payload;
pub use emerging_map::run as emerging_map;
#[cfg(feature = "flow_formula")]
pub mod search;
mod tables;
pub use follow_list::inclusion;
pub use payload::{with_payloads, with_progress, PayloadCache};
#[cfg(test)]
mod tests;
mod validate;

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Out, Value};

const VERSION: &str = "flow-reports/1";
// Keep dispatch separate from readiness. The browser registry must not retain
// function pointers to the optional statistical engines in the flowtab binary.
macro_rules! reports {
    ($($name:ident => $needs:expr),+ $(,)?) => {
        $(mod $name;)+
        const REPORTS: &[(&str, &[&str])] = &[$((stringify!($name), $needs)),+];

        /// Evaluate one engine on the projected inputs of a readiness response.
        /// Null denotes a registered engine without a payload. Never cache an error.
        pub fn report_payload(id: &str, inputs: &Value, settings: &Value) -> Result<Value> {
            if !matches!(inputs, Value::Obj(_)) || !matches!(settings, Value::Obj(_)) {
                return Err(bad());
            }
            validate::settings(id, settings)?;
            match id {
                $(stringify!($name) => $name::evaluate(inputs, settings),)+
                _ => Err(bad()),
            }
        }
    };
}

reports! {
    blank => &["blank", "order"],
    quality => &["order", "qc"],
    occurrence => &["sample", "limits", "blank"],
    paired => &["sample", "pair", "group", "limits"],
    coverage => &["sample", "limits", "threshold"],
    emerging => &["sample", "campaign", "history"],
    mixtures => &["sample", "limits"],
    fingerprint => &["sample", "group"],
    campaigns => &["sample", "campaign", "limits", "history"],
    follow_up => &["sample"],
    libraries => &["library_before", "library_after"],
    agreement => &["sample", "aliquot", "methods", "limits"],
}

fn bad() -> Error {
    Error::new("error.badView")
}
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a Value> {
    v.get(k).ok_or_else(bad)
}
fn key<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    field(v, k)?
        .str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(bad)
}
fn array<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    match field(v, k)? {
        Value::Arr(a) => Ok(a),
        _ => Err(bad()),
    }
}
/// A positive number of the settings, `default` when it is not written.
fn setting(s: &Value, k: &str, default: f64) -> Result<f64> {
    match s.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.f64().filter(|x| x.is_finite() && *x > 0.).ok_or_else(bad),
    }
}
fn comma(o: &mut Out, i: usize) {
    if i > 0 {
        o.raw(",");
    }
}
fn list(o: &mut Out, a: &[&str]) {
    o.raw("[");
    for (i, k) in a.iter().enumerate() {
        comma(o, i);
        o.str(k);
    }
    o.raw("]");
}
fn registry(o: &mut Out) {
    o.raw("[");
    for (i, (id, needs)) in REPORTS.iter().enumerate() {
        comma(o, i);
        o.raw(r#"{"id":"#)
            .str(id)
            .raw(r#","version":1,"requires":"#);
        list(o, needs);
        o.raw("}");
    }
    o.raw("]");
}

/// One bounded slot for each node. No user-supplied cached answers.
#[derive(Default)]
pub struct Cache {
    slots: Vec<(String, String)>,
}

impl Cache {
    /// An empty selection returns the registry without loading a table.
    pub fn run(&mut self, bytes: &[u8]) -> Result<String> {
        let req = parse(bytes)?;
        if key(&req, "schema")? != "flow-report-input/1" {
            return Err(bad());
        }
        let nodes = field(&req, "reports")?;
        if !matches!(nodes, Value::Obj(_)) {
            return Err(bad());
        }
        for (id, options) in nodes.entries() {
            validate::settings(id, options)?;
        }
        let mut o = Out::default();
        o.raw(r#"{"schema":"#).str(VERSION).raw(r#","registry":"#);
        registry(&mut o);
        if !nodes.entries().is_empty() {
            validate::filenames(array(field(&req, "samples")?, "samples")?)?;
            validate::filenames(array(field(&req, "attrib")?, "files")?)?;
            let data = input::prepare(&req)?;
            o.raw(r#","inputs":"#).raw(&data.json);
            self.selected(&mut o, &data, nodes);
        } else {
            o.raw(r#","nodes":[]"#);
        }
        o.raw("}");
        Ok(o.0)
    }

    fn selected(&mut self, o: &mut Out, data: &input::Prepared, nodes: &Value) {
        self.slots.resize_with(REPORTS.len(), Default::default);
        o.raw(r#","nodes":["#);
        let mut n = 0;
        for (i, &(id, needs)) in REPORTS.iter().enumerate() {
            let Some(settings) = nodes.get(id) else {
                continue;
            };
            comma(o, n);
            n += 1;
            let params = value_text(settings);
            let mut src = Out::default();
            src.raw(r#"{"id":"#)
                .str(id)
                .raw(r#","version":1,"settings":"#)
                .raw(&params);
            src.raw(r#","source":"#).str(&data.source);
            if needs.contains(&"limits") {
                src.raw(r#","limits":"#).str(&data.limits);
            }
            for (field, digest) in &data.sources {
                let uses = match id {
                    "blank" => matches!(*field, "method" | "known_background"),
                    "quality" => matches!(*field, "method" | "instrument" | "qc_kind"),
                    "agreement" => *field == "tables",
                    _ => false,
                };
                if uses {
                    src.raw(",").str(field).raw(":").str(digest);
                }
            }
            let hash = sha256_hex(src.0.as_bytes());
            let slot = &mut self.slots[i];
            if slot.0 != hash {
                src.raw(r#","cache_key":"#).str(&hash);
                evaluate(&mut src, data, needs, settings);
                *slot = (hash, src.0);
            }
            o.raw(&slot.1);
        }
        o.raw("]");
    }
}

fn evaluate(o: &mut Out, data: &input::Prepared, needs: &[&str], settings: &Value) {
    // These resources live outside the attribution table. A report can only
    // declare its own versioned source references, never override sample facts.
    let external = [
        "threshold",
        "history",
        "library_before",
        "library_after",
        "methods",
    ];
    let sources = settings.get("sources");
    let invalid = sources.is_some_and(|v| {
        !matches!(v, Value::Obj(_))
            || v.entries().iter().any(|(k, s)| {
                !needs.contains(&k.as_str())
                    || !external.contains(&k.as_str())
                    || s.str().is_none_or(|x| x.trim().is_empty())
            })
    });
    // Only a report that names other tables depends on what they hold.
    let (available, incomplete) = match &data.tables {
        Some((common, incomplete)) if settings.get("tables").is_some() => {
            (common, data.incomplete || *incomplete)
        }
        _ => (&data.available, data.incomplete),
    };
    let missing: Vec<_> = needs
        .iter()
        .copied()
        .filter(|k| !available.contains(k) && sources.and_then(|v| v.get(k)).is_none())
        .collect();
    let status = if invalid || !matches!(settings, Value::Obj(_)) {
        "failed"
    } else if !data.usable || missing.contains(&"sample") || missing.len() == needs.len() {
        "unavailable"
    } else if !missing.is_empty() || incomplete {
        "partial"
    } else {
        "ready"
    };
    o.raw(r#","status":"#).str(status).raw(r#","missing":"#);
    list(o, &missing);
    if status == "failed" {
        o.raw(r#","reason":"invalid_settings""#);
    }
    if !data.usable {
        o.raw(r#","no_measurements":true"#);
    }
    o.raw("}");
}

/// One-shot native entry point. A session can retain a Cache instead.
pub fn run(bytes: &[u8]) -> Result<String> {
    Cache::default().run(bytes)
}
