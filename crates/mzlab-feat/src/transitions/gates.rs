//! The optional shape gates of `chrom.transitions@3` (`min_half`, `max_fwhm`, `max_asym`, all 0 = off): the one implementation of
//! `mzlab_core::shape_gates`, judged on the edges the integrator found. A peak (`ok`/`edge`) that misses one is flagged `bad_shape`, state
//! `forced`, its numbers kept; while every gate is off nothing is measured and the bytes stay as they were.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::peak1d::Found;
use mzlab_core::shape_gates::{Check, ShapeGates};

use super::traces::Channel;

/// The gate parameters of the step, in the order of the descriptor.
pub(super) const NAMES: [&str; 3] = ["min_half", "max_fwhm", "max_asym"];

/// The gates of the parameters of a job; a value out of range (`max_asym` under 1 and not 0, a `min_half` that is not a whole count, a negative
/// one) is `err.transitions.param`, so the step never runs on a limit it cannot judge.
pub(super) fn of(params: &[(String, Value)]) -> Result<ShapeGates> {
    let mut g = ShapeGates::default();
    for (k, v) in params.iter().filter(|(k, _)| NAMES.contains(&k.as_str())) {
        let text = match v {
            Value::Num(n) => n.to_string(),
            v => v.str().unwrap_or("").to_string(),
        };
        if g.set(k, &text) != Some(true) {
            return Err(Error::new("err.transitions.param")
                .with("param", k.as_str())
                .with("value", text));
        }
    }
    Ok(g)
}

/// The three checks of the peak `f` of the channel `c` (empty while every gate is off).
pub(super) fn checks(g: &ShapeGates, c: &Channel, f: &Found) -> Vec<Check> {
    if !g.on() {
        return Vec::new();
    }
    let at = |t: f64| c.t.iter().position(|x| *x == t);
    match (at(f.left), at(f.right)) {
        (Some(lo), Some(hi)) => g.span_checks(&c.t, &c.y, lo, hi),
        _ => Vec::new(),
    }
}

/// The columns the gates add to the `peaks` output, only while one is on: the three measured numbers and the failed checks.
pub(super) const HEAD: &str = ",gate_half_pts,gate_fwhm_s,gate_asym,shape_check";

/// The cells of `HEAD` for one peak: the values of the checks (empty without a peak) and the failed ones as `half_pts 2 < 3`, `; ` between them.
pub(super) fn cells(cs: &[Check]) -> String {
    let v = |name: &str| {
        cs.iter()
            .find(|c| c.name == name)
            .and_then(|c| c.value)
            .map_or(String::new(), |x| x.to_string())
    };
    let failed: Vec<String> = cs.iter().filter(|c| !c.pass).map(Check::phrase).collect();
    format!(
        ",{},{},{},{}",
        v("half_pts"),
        v("fwhm_s"),
        v("asym"),
        failed.join("; ")
    )
}
