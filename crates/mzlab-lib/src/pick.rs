//! Which library packages to download by default: the MS2 scans of the open files decide the polarity, the catalogue says what the packages weigh.
//! One rule for the site, the app and the CLI (`lib default`): the callers only count the scans (`Counts`), this module chooses and writes `lib-default/1`.

use crate::energy::EnergyCounts;
use crate::error::{Error, Result};
use serde_json::{json, Value};

/// MS2 scans of the open files by polarity, and whether the files are GC-EI (their spectra have no precursor: only an EI package is of use).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub files: u64,
    pub pos: u64,
    pub neg: u64,
    pub unknown: u64,
    pub gc_ei: bool,
}

/// A package of the catalogue (`libraries/2`, `libraries[]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pkg {
    pub id: String,
    pub name: String,
    /// One line on what the package holds and what sets it apart (`description` of the catalogue; empty when it has none).
    pub description: String,
    /// 1 positive, -1 negative, 0 both (the lab standards).
    pub polarity: i64,
    pub size: u64,
    /// `"optional": true` in the catalogue: available to download by name, never part of the pick for LC files.
    pub optional: bool,
    /// Electron ionisation spectra (`"tech": "gc_ei"` in the row of the package under `sources`): the pick for GC-EI files.
    pub ei: bool,
    /// Spectra taken at one energy, at several, or with none stated (`energies` of the catalogue).
    pub energies: Option<EnergyCounts>,
    /// `merged` (repeats left out) or `kept` (`replicates` of the catalogue).
    pub replicates: Option<String>,
}

/// Why the packages were chosen; the text of each is a key of `lang/` on the page (`lib.pick.reason.<key>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Only positive MS2 scans.
    PositiveOnly,
    /// Only negative MS2 scans.
    NegativeOnly,
    /// Both polarities in the files (mixed files or several files).
    Mixed,
    /// No file is open: both polarities (the owner's choice).
    NoFile,
    /// Files without MS2 scans of a known polarity: both polarities.
    NoMs2,
    /// GC-EI data: the EI packages, no LC package.
    GcEi,
}

impl Reason {
    pub fn key(self) -> &'static str {
        match self {
            Reason::PositiveOnly => "positive_only",
            Reason::NegativeOnly => "negative_only",
            Reason::Mixed => "mixed",
            Reason::NoFile => "no_file",
            Reason::NoMs2 => "no_ms2",
            Reason::GcEi => "gc_ei",
        }
    }
}

impl Pkg {
    /// The package in `lib-default/1`; what an older catalogue does not state is left out.
    fn to_value(&self) -> Value {
        let mut v = json!({"id": self.id, "name": self.name, "description": self.description, "polarity": self.polarity, "size_bytes": self.size});
        if let Some(e) = self.energies {
            v["energies"] = e.to_value();
        }
        if let Some(r) = &self.replicates {
            v["replicates"] = json!(r);
        }
        v
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub reason: Reason,
    /// The packages to download, in catalogue order.
    pub packages: Vec<Pkg>,
}

/// The `libraries` of a `libraries/2` catalogue text; the error `lib.dl.err.catalog` when it is not one.
pub fn packages_of(catalog: &str) -> Result<Vec<Pkg>> {
    let bad = |d: &str| Error::new("lib.dl.err.catalog").with("detail", d);
    let v: Value = serde_json::from_str(catalog).map_err(|_| bad("json"))?;
    if v.get("format").and_then(Value::as_str) != Some("libraries/2") {
        return Err(bad("format"));
    }
    let list = v
        .get("libraries")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("libraries"))?;
    // the technique stands with the sources of the catalogue, under the same id
    let ei: Vec<&str> = v
        .get("sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|s| s.get("tech").and_then(Value::as_str) == Some("gc_ei"))
        .filter_map(|s| s.get("id")?.as_str())
        .collect();
    Ok(list
        .iter()
        .filter_map(|p| {
            // only -1, 0 and 1 are polarities of the schema
            let polarity = match p.get("polarity") {
                None | Some(Value::Null) => 0,
                // an integer outside -1..=1 (or one that does not fit i64) is no polarity of the schema; a value that is no integer counts as 0
                Some(v) if v.is_u64() || v.is_i64() => {
                    v.as_i64().filter(|n| (-1..=1).contains(n))?
                }
                Some(_) => 0,
            };
            let id = p.get("id")?.as_str()?;
            Some(Pkg {
                id: id.to_string(),
                name: p
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                description: p
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                polarity,
                size: p.get("size").and_then(Value::as_u64).unwrap_or(0),
                optional: p.get("optional").and_then(Value::as_bool) == Some(true),
                ei: ei.contains(&id),
                energies: EnergyCounts::from_value(p.get("energies")),
                replicates: p
                    .get("replicates")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        })
        .collect())
}

/// The packages for these scans (never an `optional` one for LC files). GC-EI files get the EI packages alone. A package of one polarity goes with the scans of that polarity; the packages of both polarities (standards) always go.
pub fn pick(c: &Counts, pkgs: &[Pkg]) -> Pick {
    let (reason, pos, neg) = if c.gc_ei && c.pos + c.neg == 0 {
        (Reason::GcEi, false, false)
    } else if c.files == 0 {
        (Reason::NoFile, true, true)
    } else if c.pos > 0 && c.neg == 0 {
        (Reason::PositiveOnly, true, false)
    } else if c.neg > 0 && c.pos == 0 {
        (Reason::NegativeOnly, false, true)
    } else if c.pos > 0 && c.neg > 0 {
        (Reason::Mixed, true, true)
    } else {
        (Reason::NoMs2, true, true)
    };
    let packages = pkgs
        .iter()
        .filter(|p| match p.polarity {
            _ if reason == Reason::GcEi => p.ei,
            _ if p.optional => false,
            1 => pos,
            -1 => neg,
            _ => pos || neg,
        })
        .cloned()
        .collect();
    Pick { reason, packages }
}

impl Pick {
    pub fn total_bytes(&self) -> u64 {
        self.packages.iter().map(|p| p.size).sum()
    }

    /// The polarity word of the answer: `pos`, `neg`, `both` or `none` (also for GC-EI files, which have no electrospray polarity).
    pub fn polarity(&self) -> &'static str {
        if self.reason == Reason::GcEi {
            return "none";
        }
        let (p, n) = (
            self.packages.iter().any(|p| p.polarity == 1),
            self.packages.iter().any(|p| p.polarity == -1),
        );
        match (p, n) {
            (true, true) => "both",
            (true, false) => "pos",
            (false, true) => "neg",
            _ => "none",
        }
    }

    /// `lib-default/1`: stable keys, the reason as a word, the sizes in bytes.
    pub fn to_json(&self, c: &Counts) -> String {
        json!({
            "schema": "lib-default/1",
            "polarity": self.polarity(),
            "reason": self.reason.key(),
            "files": c.files,
            "ms2_scans": {"pos": c.pos, "neg": c.neg, "unknown": c.unknown},
            "gc_ei": c.gc_ei,
            "packages": self.packages.iter().map(Pkg::to_value).collect::<Vec<_>>(),
            "total_bytes": self.total_bytes(),
        })
        .to_string()
    }
}

/// `pick` from the texts the page and the CLI have: the catalogue and the counts as `{"files":N,"pos":N,"neg":N,"unknown":N,"gc_ei":bool}`.
pub fn pick_json(catalog: &str, counts: &str) -> Result<String> {
    let v: Value = serde_json::from_str(counts)
        .map_err(|_| Error::new("lib.dl.err.catalog").with("detail", "counts"))?;
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let c = Counts {
        files: n("files"),
        pos: n("pos"),
        neg: n("neg"),
        unknown: n("unknown"),
        gc_ei: v.get("gc_ei").and_then(Value::as_bool).unwrap_or(false),
    };
    Ok(pick(&c, &packages_of(catalog)?).to_json(&c))
}

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;
