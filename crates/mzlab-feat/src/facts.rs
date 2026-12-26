//! What the `.mzidx` of a file says about how it was acquired, for the `columns` of the meta of a `.mzfeat` (the exports describe each sample with it).

use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{Out, Value};

/// Facts of one input file, read from its index (no peak is read).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileFacts {
    /// Polarity of most MS1 scans: 1, -1, or 0 when unknown or tied.
    pub polarity: i8,
    /// Mean resolving power declared by the MS1 scans; 0 when none declares it.
    pub resolution: f64,
    /// `ms1` (no MS2), `dda`, `dia` (most MS2 scans isolate a window wider than 5 m/z) or `mrm` (chromatograms and no MS1).
    pub acquisition: String,
    /// Analyzer named by most MS1 scans (`an`), empty when none does.
    pub instrument: String,
    /// RT (minutes) of the first and the last MS1 scan; `None` when the file has no MS1 scan. The gap filling reads it to tell a cell not measured from an absent one.
    pub rt_range: Option<(f64, f64)>,
}

/// The facts of a file from its index.
pub fn file_facts<R: ReadAt>(index: &Index<R>) -> FileFacts {
    facts_in(index, None)
}

/// The facts of the scans of `polarity` (`None` or 0 = all): in a table of one polarity, a file that switches counts as one with only those scans. A file with
/// no MS1 scan of it keeps its own facts.
pub fn facts_in<R: ReadAt>(index: &Index<R>, polarity: Option<i8>) -> FileFacts {
    let polarity = polarity.unwrap_or(0);
    let held = |p: i8| {
        index
            .scans
            .iter()
            .any(|s| s.level == 1 && s.polarity.signum() == p)
    };
    let other = if polarity != 0 && held(polarity) {
        -polarity
    } else {
        0
    };
    let (mut sign, mut res, mut nres, mut ms1, mut ms2) = (0i64, 0.0f64, 0u32, 0u32, 0u32);
    let mut an: Vec<(&str, u32)> = Vec::new();
    let mut wide = 0u32;
    let mut rt_range: Option<(f64, f64)> = None;
    for s in index
        .scans
        .iter()
        .filter(|s| other == 0 || s.polarity.signum() != other)
    {
        if s.level == 1 {
            ms1 += 1;
            rt_range = Some(rt_range.map_or((s.rt, s.rt), |(a, b)| (a.min(s.rt), b.max(s.rt))));
            sign += i64::from(s.polarity.signum());
            if let Some(x) = s.res {
                res += x;
                nres += 1;
            }
            if let Some(a) = s.an.as_deref() {
                match an.iter_mut().find(|(n, _)| *n == a) {
                    Some(e) => e.1 += 1,
                    None => an.push((a, 1)),
                }
            }
        } else if s.level >= 2 {
            ms2 += 1;
            wide += u32::from(s.wide_window().is_some());
        }
    }
    let chroms = index.run.get("n_chromatograms").and_then(Value::f64);
    let acquisition = if ms1 == 0 && chroms.is_some_and(|c| c > 0.0) {
        "mrm"
    } else if ms2 == 0 {
        "ms1"
    } else if wide * 2 > ms2 {
        "dia"
    } else {
        "dda"
    };
    FileFacts {
        polarity: sign.signum() as i8,
        resolution: if nres > 0 { res / f64::from(nres) } else { 0.0 },
        acquisition: acquisition.to_string(),
        instrument: an
            .iter()
            .max_by_key(|e| e.1)
            .map_or("", |e| e.0)
            .to_string(),
        rt_range,
    }
}

/// The polarity to read a file with: the one asked for, else (`None` or 0, all the scans) the one of its MS1 scans, positive when unknown.
pub fn polarity_of<R: ReadAt>(index: &Index<R>, asked: Option<i8>) -> i8 {
    match asked {
        Some(p) if p != 0 => p,
        _ if file_facts(index).polarity < 0 => -1,
        _ => 1,
    }
}

impl FileFacts {
    /// The object of the meta `columns`, in a fixed order.
    pub fn write(&self, j: &mut Out) {
        j.raw("{\"polarity\":")
            .int(i64::from(self.polarity))
            .raw(",\"resolution\":")
            .int(self.resolution.round() as i64)
            .raw(",\"acquisition\":")
            .str(&self.acquisition)
            .raw(",\"instrument\":")
            .str(&self.instrument);
        if let Some((a, b)) = self.rt_range {
            j.raw(",\"rt_range\":[").num(a).raw(",").num(b).raw("]");
        }
        j.raw("}");
    }

    /// Reads back what `write` wrote (missing fields are the default).
    pub fn from_json(v: &Value) -> FileFacts {
        let text = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
        FileFacts {
            polarity: v.get("polarity").and_then(Value::f64).unwrap_or(0.0) as i8,
            resolution: v.get("resolution").and_then(Value::f64).unwrap_or(0.0),
            acquisition: text("acquisition"),
            instrument: text("instrument"),
            rt_range: match (
                v.get("rt_range").and_then(|a| a.at(0)).and_then(Value::f64),
                v.get("rt_range").and_then(|a| a.at(1)).and_then(Value::f64),
            ) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            },
        }
    }
}
