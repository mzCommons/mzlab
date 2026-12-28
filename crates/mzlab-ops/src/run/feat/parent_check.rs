//! Resolve the parent before generating hypotheses or scoring product links.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::statref::RefOpts;
use mzlab_feat::evid::parent_at::places;
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::table::Aligned;
use mzlab_feat::tp::parent_evidence::{assess, Decision};
use mzlab_feat::tp::{TpRoles, OFFSET_MAX};

/// The retention time of the parent when the file does not say it: the strongest row of the table with its ion within 5 ppm (on a unit-resolution
/// table, within the offset the low-resolution Dig accepts for the parent, `OFFSET_MAX` Da) among the best places (`parent_at::places`: in the files `t0`
/// first, and as a member of the row of its own fragment when no row has it as reference ion).
fn strongest(t: &Aligned, mz: f64, tol: f64, t0: &[usize]) -> Result<f64> {
    let total = |r: usize| -> f64 { (0..t.n_files).filter_map(|k| t.measured(r, k)).sum() };
    let best = places(t, mz, tol, None, t0)
        .into_iter()
        .max_by(|a, b| total(a.row).total_cmp(&total(b.row)));
    best.map(|p| p.rt)
        .ok_or_else(|| Error::new("err.flow.link.parent").with("mz", mz))
}

pub(super) fn resolve(table: &[u8], ion: f64, rt: Option<f64>, roles: &TpRoles) -> Result<f64> {
    let (t, meta) = read_table_from(&mut Slice(table), table.len() as u64)?;
    let unit = meta
        .get("recipe")
        .and_then(Value::str)
        .is_some_and(mzlab_feat::recipe::is_unit_text);
    let tol = if unit { OFFSET_MAX } else { ion * 5e-6 };
    // A baseline-only lookup estimates retention from the strongest row.
    // In a treatment series, intensity alone cannot resolve competing parents.
    let rt = match rt {
        None if roles.treated.is_empty() => Some(strongest(&t, ion, tol, &roles.t0)?),
        other => other,
    };
    check(&t, ion, tol, rt, roles, unit)
}

fn check(
    t: &Aligned,
    ion: f64,
    tol: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    unit: bool,
) -> Result<f64> {
    let mut found = places(t, ion, tol, rt, &roles.t0);
    // Match the unit-resolution product gate: the broad offset window can
    // include distinct ions. Equal offsets still require a user choice.
    if unit && found.len() > 1 {
        let offset = |p: &mzlab_feat::evid::parent_at::Place| {
            (p.member_mz.unwrap_or(t.mz[p.row]) - ion).abs()
        };
        let nearest = found.iter().map(offset).fold(f64::INFINITY, f64::min);
        found.retain(|p| offset(p) == nearest);
    }
    let candidate = match found.as_slice() {
        [] if rt.is_some() && !places(t, ion, tol, None, &roles.t0).is_empty() => {
            return Err(Error::new("err.flow.link.parentRetention"))
        }
        [] => return Err(Error::new("err.flow.link.parent").with("mz", ion)),
        [p] => p,
        _ => return Err(Error::new("err.flow.link.parentAmbiguous")),
    };
    let at = rt.unwrap_or(candidate.rt);
    // A family member has no independent area trace. Do not use the
    // representative's curve to reject it, or pool independent conditions.
    if candidate.member_mz.is_none() && roles.conditions.len() <= 1 && !roles.t0.is_empty() {
        let evidence = assess(t, roles, ion, tol, at, RefOpts::default().drop);
        match evidence.decision {
            Decision::BlankDominated => return Err(Error::new("err.flow.link.parentBlank")),
            Decision::Flat => return Err(Error::new("err.flow.link.parentFlat")),
            _ => {}
        }
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mzlab_feat::table::{CELL_DETECTED, CELL_FILLED};

    #[test]
    fn only_observations_can_stop_a_series() {
        let mut t = Aligned::with_capacity(4, 1);
        t.mz.push(100.0);
        t.rt.push(1.0);
        t.area.extend([20., 30., 2., 1.]);
        t.state.extend([CELL_DETECTED; 4]);
        let r = TpRoles {
            t0: vec![0],
            blank: vec![1],
            treated: vec![2, 3],
            minutes: vec![0., f64::NAN, 1., 2.],
            ..Default::default()
        };
        let resolve = |t: &Aligned, rt| check(t, t.mz[0], 0.001, rt, &r, false).map_err(|e| e.key);
        assert_eq!(resolve(&t, None).unwrap_err(), "err.flow.link.parentBlank");
        t.state[1] = CELL_FILLED;
        assert_eq!(resolve(&t, None).unwrap(), 1.);
        t.area = vec![20., 30., 20., 20.];
        assert_eq!(
            resolve(&t, Some(1.)).unwrap_err(),
            "err.flow.link.parentFlat"
        );
        assert_eq!(
            resolve(&t, Some(3.)).unwrap_err(),
            "err.flow.link.parentRetention"
        );
        t.mz.push(t.mz[0]);
        t.rt.push(1.2);
        t.state.extend([CELL_DETECTED; 4]);
        t.area.extend([50., 1., 10., 5.]);
        assert_eq!(
            resolve(&t, Some(1.)).unwrap_err(),
            "err.flow.link.parentAmbiguous"
        );
        assert_eq!(resolve(&t, Some(1.4)).unwrap(), 1.4);
        let unit = |t: &Aligned| check(t, t.mz[1], OFFSET_MAX, None, &r, true);
        assert_eq!(unit(&t).unwrap_err().key, "err.flow.link.parentAmbiguous");
        t.mz[1] += OFFSET_MAX / 2.;
        assert_eq!(unit(&t).unwrap(), t.rt[1]);
        t.mz[1] = t.mz[0];
        t.rt[1] = 4.;
        t.height = vec![1.; 8];
        t.width = vec![0.2; 8];
        t.apex_rt = vec![1., 1., 1., 1., 4., 4., 4., 4.];
        let bytes = mzlab_feat::store::write_table(
            &t,
            &mzlab_feat::recipe::Recipe::default(),
            &Default::default(),
        );
        assert_eq!(
            super::resolve(&bytes, t.mz[0], None, &r).unwrap_err().key,
            "err.flow.link.parentAmbiguous"
        );
        assert_eq!(super::resolve(&bytes, t.mz[0], Some(4.), &r).unwrap(), 4.);
    }
}
