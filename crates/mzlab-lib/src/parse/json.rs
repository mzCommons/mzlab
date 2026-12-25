//! The JSON libraries: an array of objects, or objects one after the other. The bytes of one object are gathered, then read with `serde_json`.

use super::*;
use serde_json::Value;

/// A JSON object larger than this is skipped (counted as broken).
const MAX_OBJECT: usize = 32 << 20;

impl<F: FnMut(Spectrum)> Parser<F> {
    pub(super) fn push_json(&mut self, data: &[u8]) {
        for &b in data {
            if self.depth == 0 {
                if b == b'{' {
                    self.depth = 1;
                    self.in_str = false;
                    self.esc = false;
                    self.obj.clear();
                    self.obj_skip = false;
                    self.obj.push(b);
                }
                continue;
            }
            if !self.obj_skip {
                if self.obj.len() >= MAX_OBJECT {
                    self.obj_skip = true;
                    self.obj.clear();
                    self.obj.shrink_to_fit();
                    self.stats.dropped += 1;
                    self.stats.broken += 1;
                } else {
                    self.obj.push(b);
                }
            }
            if self.in_str {
                if self.esc {
                    self.esc = false;
                } else if b == b'\\' {
                    self.esc = true;
                } else if b == b'"' {
                    self.in_str = false;
                }
                continue;
            }
            match b {
                b'"' => self.in_str = true,
                b'{' | b'[' => self.depth += 1,
                b'}' | b']' => {
                    self.depth -= 1;
                    if self.depth == 0 {
                        if !self.obj_skip {
                            let o = std::mem::take(&mut self.obj);
                            self.json_object(&o);
                            self.obj = o;
                            self.obj.clear();
                        }
                        self.obj_skip = false;
                    }
                }
                _ => {}
            }
        }
    }

    fn json_object(&mut self, bytes: &[u8]) {
        let v: Value = match serde_json::from_slice(bytes) {
            Ok(v) => v,
            Err(_) => {
                self.stats.dropped += 1;
                self.stats.broken += 1;
                return;
            }
        };
        let mut rec = self.new_rec();
        flatten(&v, &mut rec, 0);
        let s = finish(
            &mut rec,
            &mut self.stats,
            false,
            CommaMode::Undecided,
            &mut self.ev,
        );
        rec.reset();
        self.spare = Some(rec);
        if let Some(s) = s {
            (self.cb)(s);
        }
    }
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) if a.iter().all(|x| !x.is_object() && !x.is_array()) => {
            a.first().and_then(scalar)
        }
        _ => None,
    }
}

/// Peaks from `[[mz, i], …]`, a JSON string of that, or «mz:i mz:i» / «mz i;mz i» text.
fn peaks_from(v: &Value, rec: &mut Rec) {
    match v {
        Value::Object(o) => parallel_peaks(o, rec),
        Value::Array(a) => {
            for p in a {
                if let Value::Array(pair) = p {
                    if let (Some(m), Some(i)) =
                        (pair.first().and_then(num_of), pair.get(1).and_then(num_of))
                    {
                        rec.peak(m, i);
                    }
                } else if let Value::Object(o) = p {
                    let m = o.get("mz").or_else(|| o.get("m/z")).and_then(num_of);
                    let i = o.get("intensity").or_else(|| o.get("i")).and_then(num_of);
                    if let (Some(m), Some(i)) = (m, i) {
                        rec.peak(m, i);
                    }
                }
            }
        }
        Value::String(s) => {
            let t = s.trim();
            if t.starts_with('[') {
                if let Ok(j) = serde_json::from_str::<Value>(t)
                    && j.is_array()
                {
                    peaks_from(&j, rec);
                }
            } else if t.contains([';', '\n']) {
                let mut ev = CommaEvidence::default();
                let mut st = Stats::default();
                t.split('\n')
                    .for_each(|l| rec.peaks_text(l, CommaMode::Undecided, &mut ev, &mut st));
            } else {
                for seg in t.split([' ', ';', '\n', '\t']).filter(|x| !x.is_empty()) {
                    let b = seg.as_bytes();
                    let mut pos = 0;
                    if let (Some(m), Some(i)) = (next_number(b, &mut pos), next_number(b, &mut pos))
                    {
                        rec.peak(m, i);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Peaks as two lists of equal length, `"mz"` or `"mzs"` and `"intensities"` or `"intensity"` (PROXI and matchms objects).
fn parallel_peaks(o: &serde_json::Map<String, Value>, rec: &mut Rec) {
    let list = |keys: [&str; 2]| keys.iter().find_map(|k| o.get(*k)?.as_array());
    let (Some(m), Some(i)) = (list(["mz", "mzs"]), list(["intensities", "intensity"])) else {
        return;
    };
    if m.len() == i.len() {
        for (m, i) in m.iter().zip(i) {
            if let (Some(m), Some(i)) = (num_of(m), num_of(i)) {
                rec.peak(m, i);
            }
        }
    }
}

fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Fills the record: scalar members of this level first, then `metaData` name/value lists, then the nested objects (MoNA «compound»).
fn flatten(v: &Value, rec: &mut Rec, depth: u32) {
    let Value::Object(o) = v else { return };
    if depth > 4 {
        return;
    }
    if rec.mz.is_empty() {
        parallel_peaks(o, rec);
    }
    for (k, val) in o {
        let key = key_of(k);
        if matches!(key.as_str(), "peaks" | "peaksjson" | "spectrum") {
            if rec.mz.is_empty() {
                peaks_from(val, rec);
            }
        } else if let (true, Value::Array(a)) =
            (matches!(key.as_str(), "collisionenergy" | "ce"), val)
        {
            // stepped energies: all of them, not the first one
            let all: Vec<String> = a.iter().filter_map(scalar).collect();
            rec.field_str(&key, &all.join(", "));
        } else if let Some(s) = scalar(val) {
            rec.field_str(&key, &s);
        }
    }
    for (k, val) in o {
        let key = key_of(k);
        if let Value::Array(a) = val {
            if key == "names"
                && let Some(n) = a.iter().find_map(|x| x.get("name").and_then(scalar))
            {
                rec.field(K::Name, &n);
            }
            for item in a {
                if let Value::Object(m) = item
                    && let (Some(n), Some(val)) = (
                        m.get("name").and_then(scalar),
                        m.get("value").and_then(scalar),
                    )
                    && m.len() <= 6
                    && m.contains_key("value")
                {
                    rec.field_str(&key_of(&n), &val);
                }
            }
        }
    }
    for (k, val) in o {
        match val {
            Value::Object(_) => flatten(val, rec, depth + 1),
            Value::Array(a)
                if matches!(
                    key_of(k).as_str(),
                    "compound" | "library" | "submitter" | "meta"
                ) =>
            {
                for x in a {
                    flatten(x, rec, depth + 1);
                }
            }
            _ => {}
        }
    }
}
