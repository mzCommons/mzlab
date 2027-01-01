//! Retention index from an n-alkane series: the series (`ri-ladder/1`), the index of a retention time (van den Dool and Kratz for a temperature
//! programme, Kovats for an isothermal run) and its JSON. The series is found in a run by `ri_find`; no index is given outside the series.

use crate::error::{Error, Result};
use crate::json::{parse, round, Out, Value};

/// The column the integrations table gains with `--alkanes`.
pub const COLUMN: &str = "ri";

/// How the retention time becomes an index between two alkanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// van den Dool and Kratz: linear in the retention time (temperature programme).
    Linear,
    /// Kovats: linear in the logarithm of the adjusted retention time `rt - t0` (isothermal).
    Log,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Linear => "linear",
            Method::Log => "log",
        }
    }

    pub fn parse(s: &str) -> Result<Method> {
        match s {
            "linear" => Ok(Method::Linear),
            "log" => Ok(Method::Log),
            _ => Err(Error::new("err.ri.ladder").with("why", format!("method {s}"))),
        }
    }
}

/// One n-alkane of the series.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub carbons: u32,
    pub rt: f64,
    /// The molecular ion was seen in its spectrum; else the carbon number comes from its place in the series.
    pub molecular_ion: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ladder {
    pub method: Method,
    /// Dead time (min), for `Method::Log` only.
    pub t0: Option<f64>,
    pub members: Vec<Member>,
}

impl Ladder {
    /// At least two alkanes with retention time and carbon number rising together; `Log` needs a dead time before the first one.
    pub fn new(method: Method, t0: Option<f64>, members: Vec<Member>) -> Result<Ladder> {
        let bad = |why: &str| Error::new("err.ri.ladder").with("why", why);
        if members.len() < 2 {
            return Err(bad("fewer than two alkanes"));
        }
        if members.iter().any(|m| !m.rt.is_finite() || m.carbons == 0) {
            return Err(bad("a member without retention time or carbon number"));
        }
        if members
            .windows(2)
            .any(|w| w[1].rt <= w[0].rt || w[1].carbons <= w[0].carbons)
        {
            return Err(bad("retention times and carbon numbers must both rise"));
        }
        let t0 = match method {
            Method::Linear => None,
            Method::Log => match t0 {
                Some(t) if t.is_finite() && t >= 0.0 && t < members[0].rt => Some(t),
                _ => return Err(Error::new("err.ri.t0")),
            },
        };
        Ok(Ladder {
            method,
            t0,
            members,
        })
    }

    /// The index of a retention time (min), or `None` outside the series (never extrapolated).
    pub fn index_at(&self, rt: f64) -> Option<f64> {
        let w = self
            .members
            .windows(2)
            .find(|w| rt >= w[0].rt && rt <= w[1].rt)?;
        let (a, b) = (w[0], w[1]);
        let x = |t: f64| match self.t0 {
            Some(t0) => libm::log(t - t0),
            None => t,
        };
        let step = f64::from(b.carbons - a.carbons);
        let frac = (x(rt) - x(a.rt)) / (x(b.rt) - x(a.rt));
        Some(100.0 * (f64::from(a.carbons) + step * frac))
    }

    /// `index_at` rounded to one decimal, the precision shown everywhere.
    pub fn shown_at(&self, rt: f64) -> Option<f64> {
        self.index_at(rt).map(|v| round(v, 1))
    }

    /// The integrations table (`manint::table_text` CSV, with or without other columns) with the last column `ri`: the index at the apex
    /// (`apex_rt_min`), empty outside the series and in a `sum` row.
    pub fn column_text(&self, csv: &str) -> Result<String> {
        let mut lines = csv.split_inclusive('\n');
        let Some(head) = lines.next() else {
            return Ok(String::new());
        };
        let head = head.trim_end_matches(['\r', '\n']);
        let at = head
            .split(',')
            .position(|c| c == "apex_rt_min")
            .ok_or_else(|| Error::new("err.manint.channel"))?;
        let col = |n: &str| head.split(',').position(|c| c == n);
        let (area, origin) = (col("area"), col("origin"));
        let mut out = format!("{head},{COLUMN}\n");
        for l in lines {
            let body = l.trim_end_matches(['\r', '\n']);
            // a row without a peak has no retention time to turn into an index
            let field = |i| crate::manint_rtref::field(body, i);
            let none = area.is_some_and(|i| field(i).parse() == Ok(0.0_f64))
                || origin.is_some_and(|i| field(i) == "no_peak");
            let cell = field(at)
                .parse::<f64>()
                .ok()
                .filter(|_| !none)
                .and_then(|t| self.shown_at(t))
                .map_or(String::new(), |v| format!("{v}"));
            out += &format!("{body},{cell}\n");
        }
        Ok(out)
    }

    /// The members `"method"`, `"t0_min"` and `"members"` of the `ri-ladder/1` document (no braces).
    pub fn write_members(&self, o: &mut Out) {
        o.raw("\"method\":")
            .str(self.method.name())
            .raw(",\"t0_min\":");
        o.opt(self.t0).raw(",\"members\":[");
        for (i, m) in self.members.iter().enumerate() {
            o.raw(if i > 0 { ",{" } else { "{" });
            o.raw("\"carbons\":").int(i64::from(m.carbons));
            o.raw(",\"rt_min\":").num(round(m.rt, 4));
            o.raw(",\"molecular_ion\":")
                .raw(if m.molecular_ion { "true" } else { "false" })
                .raw("}");
        }
        o.raw("]");
    }

    /// A `ri-ladder/1` document (as `peak alkanes` writes it, possibly edited by hand); extra members are ignored.
    pub fn parse(text: &[u8]) -> Result<Ladder> {
        let bad = |why: &str| Error::new("err.ri.ladder").with("why", why);
        let d = parse(text).map_err(|_| bad("not JSON"))?;
        if d.get("schema").and_then(Value::str) != Some("ri-ladder/1") {
            return Err(bad("not a ri-ladder/1 document"));
        }
        let method = Method::parse(d.get("method").and_then(Value::str).unwrap_or("linear"))?;
        let mut members = Vec::new();
        for m in d.get("members").map(Value::arr).unwrap_or(&[]) {
            let carbons = m.get("carbons").and_then(Value::f64);
            let rt = m.get("rt_min").and_then(Value::f64);
            let (Some(c), Some(rt)) = (carbons, rt) else {
                return Err(bad("a member without carbons or rt_min"));
            };
            if !((1.0..=200.0).contains(&c) && c.fract() == 0.0) {
                return Err(bad("carbons must be a whole number from 1 to 200"));
            }
            members.push(Member {
                carbons: c as u32,
                rt,
                molecular_ion: m.get("molecular_ion").and_then(Value::bool) == Some(true),
            });
        }
        Ladder::new(method, d.get("t0_min").and_then(Value::f64), members)
    }
}

#[cfg(test)]
#[path = "ri_tests.rs"]
mod tests;
