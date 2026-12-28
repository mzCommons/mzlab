//! `volume` of `fukui-view/1`, only when the request asks for it: the densities of f+ and f- in space (signed, electrons per cubic angstrom) from the
//! states of the maps, in the frame of the `x`, `y`, `z` of the atoms. f0 is their mean, point by point, so the reader changes index without a new run.

use super::{bad, STEP};
use crate::xtb::{Grid, ANGSTROM_TO_BOHR};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out, Value};

/// Steps that a request may ask for (angstrom).
const STEPS: std::ops::RangeInclusive<f64> = 0.1..=1.0;
/// Points of the largest volume: 16 MB for the two fields, and an answer of about the same size.
const MAX_POINTS: f64 = 1e6;

/// The step asked for: `"volume": true` (the step of the maps) or `{"step": angstrom}`; none for a missing, null or false one.
pub fn step(request: &Value) -> Result<Option<f64>> {
    let step = match request.get("volume") {
        None | Some(Value::Null | Value::Bool(false)) => return Ok(None),
        Some(Value::Bool(true)) => STEP,
        Some(v @ Value::Obj(_)) => match v.get("step") {
            None => STEP,
            Some(s) => s.f64().ok_or_else(|| bad("volume"))?,
        },
        Some(_) => return Err(bad("volume")),
    };
    if STEPS.contains(&step) {
        Ok(Some(step))
    } else {
        Err(bad("volume"))
    }
}

/// Refuses a box with too many points, before the calculation and before any memory is taken.
pub fn fits(g: &Grid) -> Result<()> {
    let points: f64 = g.n.iter().map(|&n| n as f64).product();
    if points <= MAX_POINTS {
        return Ok(());
    }
    Err(Error::new("error.fukui.volume")
        .with("points", points)
        .with("max", MAX_POINTS))
}

pub fn write(o: &mut Out, fields: &[Vec<f64>; 2], g: &Grid, step: f64) {
    o.raw(",\"volume\":{\"unit\":\"e/A3\",\"step\":").num(step);
    o.raw(",\"n\":[");
    for (k, &n) in g.n.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).int(n as i64);
    }
    o.raw("],\"origin\":[");
    for (k, v) in g.origin.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .num(round(v / ANGSTROM_TO_BOHR, 4));
    }
    o.raw("],\"axes\":[[1,0,0],[0,1,0],[0,0,1]]");
    let unit = ANGSTROM_TO_BOHR * ANGSTROM_TO_BOHR * ANGSTROM_TO_BOHR;
    for (k, field) in [",\"f_plus\":[", ",\"f_minus\":["].iter().zip(fields) {
        o.raw(k);
        for (i, v) in field.iter().enumerate() {
            // + 0.0: a value that rounds to minus zero is written as 0
            o.raw(if i > 0 { "," } else { "" })
                .num(round(v * unit, 5) + 0.0);
        }
        o.raw("]");
    }
    o.raw("}");
}
