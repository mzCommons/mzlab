//! What a confirmed phase means for the light series of the kinetic and trend steps: irradiation is read on its own clock and baseline, and the samples of
//! the dark part never enter it. A file with no confirmed phase keeps its role and time.

use crate::flow_compare::unreadable;
use mzlab_core::error::Result;
use mzlab_core::samples::{from_json, minutes_per, Sample};

/// The `samples/1` entries behind the rows the table uses: the reduced row carries no phase.
pub(crate) fn full_rows(
    samples: &[u8],
    rows: &[Option<crate::samples::Sample>],
) -> Result<Vec<Option<Sample>>> {
    let all = from_json(samples).map_err(|e| unreadable(e.key))?;
    Ok(rows
        .iter()
        .map(|row| {
            let row = row.as_ref()?;
            all.iter()
                .find(|s| s.order == row.order && s.file == row.file && s.sha256 == row.sha256)
                .cloned()
        })
        .collect())
}

fn clock(time: Option<f64>, unit: &str) -> Option<f64> {
    time.map(|t| t * minutes_per(unit))
}

/// A sample read on the irradiation clock at zero, in the same series and reactor as `s`: it wins over the end of adsorption as light zero.
fn own_zero(rows: &[Option<Sample>], s: &Sample) -> bool {
    rows.iter().flatten().any(|o| {
        o.phase_confirmed
            && o.phase == "light"
            && o.group == s.group
            && o.series == s.series
            && o.reactor_id == s.reactor_id
            && clock(o.irradiation_time, &o.irradiation_time_unit) == Some(0.0)
    })
}

/// The role and time (minutes) of the row `s` among `rows`; `kind` and `time` are what the table reads without a phase.
pub(crate) fn role_and_time(
    rows: &[Option<Sample>],
    s: &Sample,
    kind: &str,
    time: Option<f64>,
) -> (String, Option<f64>) {
    let kept = (kind.to_string(), time);
    if !s.phase_confirmed || !matches!(kind, "sample" | "t0" | "dark") {
        return kept;
    }
    let light = clock(s.irradiation_time, &s.irradiation_time_unit);
    let (role, time) = match s.phase.as_str() {
        "light" => ("sample", light.or(time)),
        "parallel_dark" => ("dark", time),
        "blank" => ("blank", time),
        "initial" | "adsorption" => ("other", None),
        // the end of adsorption is the light zero only when marked so, and only once
        "adsorbed" if light == Some(0.0) && own_zero(rows, s) => ("other", None),
        "adsorbed" if light == Some(0.0) => ("t0", light),
        _ => return kept,
    };
    (role.to_string(), time)
}

#[cfg(test)]
#[path = "flow_phase_cols_tests.rs"]
mod tests;
