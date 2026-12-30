use super::*;
use crate::table::{CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA, CELL_TARGETED};

fn series(rows: usize, state: [u8; 4], values: [f64; 4]) -> (Aligned, TpRoles) {
    let mut t = Aligned::with_capacity(4, rows);
    for i in 0..rows {
        t.mz.push(100.0);
        t.rt.push(1.0);
        t.state.extend(state);
        t.area.extend(values.map(|x| x * (i + 1) as f64));
    }
    let roles = TpRoles {
        t0: vec![0],
        blank: vec![1],
        treated: vec![3, 2],
        minutes: vec![0.0, f64::NAN, 1.0, 2.0],
        ..Default::default()
    };
    (t, roles)
}

fn check(rows: usize, state: [u8; 4], values: [f64; 4], rt: f64) -> Assessment {
    let (t, roles) = series(rows, state, values);
    assess(&t, &roles, 100.0, 0.001, rt, 0.5)
}

#[test]
fn distinguish_missing_incompatible_and_competing_parents() {
    let inspect = |n, rt| check(n, [CELL_DETECTED; 4], [10., 1., 3., 1.], rt);
    assert_eq!(inspect(0, 1.).decision, Decision::Missing);
    assert_eq!(inspect(1, 3.).decision, Decision::IncompatibleRetention);
    for n in 2..12 {
        let a = inspect(n, 1.);
        assert_eq!(a.decision, Decision::Ambiguous);
        assert_eq!(a.rows.len(), n);
    }
}

#[test]
fn decline_uses_time_order_and_never_imputes_absence() {
    let mut state = [CELL_DETECTED; 4];
    for i in 1..=20 {
        let scale = f64::from(i);
        let values = [100., 1., 5., 2.].map(|v| v * scale);
        assert_eq!(check(1, state, values, 1.).decision, Decision::Decline);
    }
    assert_eq!(
        check(1, state, [100., 1., 2., 99.], 1.).decision,
        Decision::NoDecline
    );
    assert_eq!(
        check(1, state, [100., 1., 100., 100.], 1.).decision,
        Decision::Flat
    );
    state[2] = CELL_ABSENT;
    state[3] = CELL_NA;
    let a = check(1, state, [100., 1., 0., 0.], 1.);
    assert_eq!(a.decision, Decision::NoObservedTreatment);
    assert_eq!(a.treated, vec![(3, Cell::NotMeasured), (2, Cell::Absent)]);
}

#[test]
fn only_observed_blanks_can_contradict_the_baseline() {
    let values = [100., 120., 5., 2.];
    let mut state = [CELL_DETECTED; 4];
    assert_eq!(
        check(1, state, values, 1.).decision,
        Decision::BlankDominated
    );
    for kind in [CELL_TARGETED, CELL_FILLED, CELL_ABSENT, CELL_NA] {
        state[1] = kind;
        assert_eq!(check(1, state, values, 1.).decision, Decision::Decline);
    }
    state[0] = CELL_FILLED;
    assert_eq!(
        check(1, state, values, 1.).decision,
        Decision::NoObservedBaseline
    );
}

#[test]
fn incomplete_treatment_is_not_a_flat_curve() {
    for kind in [CELL_ABSENT, CELL_NA, CELL_TARGETED, CELL_FILLED] {
        for index in [2, 3] {
            let mut state = [CELL_DETECTED; 4];
            state[index] = kind;
            let result = check(1, state, [100., 1., 100., 100.], 1.);
            assert_eq!(result.decision, Decision::IncompleteTreatment);
            assert_eq!(result.treated.len(), 2);
        }
    }
}

#[test]
fn a_stronger_isobar_outside_the_window_cannot_override_the_parent_blank() {
    for parent in [0, 1] {
        let (mut t, roles) = series(2, [CELL_DETECTED; 4], [80., 80., 8., 4.]);
        let other = 1 - parent;
        t.area.copy_within(0..4, parent * 4);
        t.rt[other] = 3.;
        t.area[other * 4..other * 4 + 4].copy_from_slice(&[4000., 1., 40., 20.]);
        let inspect = |table: &Aligned| assess(table, &roles, table.mz[parent], 0.001, 1., 0.5);
        let baseline = t.area[parent * 4];
        for kind in [CELL_DETECTED, CELL_FILLED, CELL_TARGETED, CELL_DETECTED] {
            t.state[parent * 4 + 1] = kind;
            let a = inspect(&t);
            assert_eq!(a.rows, vec![parent]);
            assert_eq!(a.baseline, Some(baseline));
            if kind == CELL_DETECTED {
                assert_eq!(a.blank, Some(baseline));
                assert_eq!(a.decision, Decision::BlankDominated);
            } else {
                assert_eq!(a.blank, None);
                assert_eq!(a.decision, Decision::Decline);
            }
        }
    }
}

#[test]
fn parent_panel_tracks_identity_across_control_and_retention_changes() {
    use crate::table::{ROLE_ISF, ROLE_M};

    // Twenty unique matches, each challenged again with an observed background.
    for hidden in [false, true] {
        for parent in [0, 1] {
            for blank in [
                CELL_ABSENT,
                CELL_NA,
                CELL_FILLED,
                CELL_TARGETED,
                CELL_DETECTED,
            ] {
                let (mut t, roles) = series(2, [CELL_DETECTED; 4], [80., 8., 40., 20.]);
                let ion = t.mz[parent];
                let other = 1 - parent;
                t.rt[other] = 3.;
                if hidden {
                    t.mz[parent] *= 0.9;
                    t.member_start = vec![0];
                    for row in 0..2 {
                        t.member_mz.push(t.mz[row]);
                        t.member_rt.push(t.rt[row] as f32);
                        t.member_role
                            .push(if row == parent { ROLE_ISF } else { ROLE_M });
                        if row == parent {
                            t.member_mz.push(ion);
                            t.member_rt.push(t.rt[row] as f32);
                            t.member_role.push(ROLE_M);
                        }
                        t.member_start.push(t.member_mz.len() as u32);
                    }
                }
                let inspect = |table: &Aligned| assess(table, &roles, ion, 0.001, 1., 0.5);
                let control = parent * 4 + 1;
                t.state[control] = blank;
                if blank != CELL_DETECTED {
                    t.area[control] = t.area[control - 1] * 2.;
                }
                let found = inspect(&t);
                assert_eq!(found.rows, [parent]);
                assert_eq!(found.decision, Decision::Decline);

                t.state[control] = CELL_DETECTED;
                t.area[control] = t.area[control - 1];
                assert_eq!(inspect(&t).decision, Decision::BlankDominated);

                // Ten pairs of equally plausible reference ions. A cleaner
                // blank on one row must not resolve an identity conflict.
                if !hidden {
                    t.rt[other] = t.rt[parent];
                    let conflict = inspect(&t);
                    assert_eq!(conflict.decision, Decision::Ambiguous);
                    assert_eq!(conflict.rows, [0, 1]);
                    assert!(conflict.treated.is_empty());
                }
            }
        }
    }
}

#[test]
fn stale_roles_cannot_borrow_evidence_from_another_row() {
    let (mut t, mut roles) = series(2, [CELL_DETECTED; 4], [10., 1., 3., 1.]);
    t.rt[1] += 10.;
    let inspect = |roles: &TpRoles| assess(&t, roles, t.mz[0], 0.001, t.rt[0], 0.5);
    roles.blank.push(t.n_files);
    assert_eq!(inspect(&roles).blank, Some(1.));
    roles.t0 = vec![t.n_files];
    assert_eq!(inspect(&roles).decision, Decision::NoObservedBaseline);
}

#[test]
fn stale_treatment_keeps_the_trace_incomplete() {
    let (t, mut roles) = series(1, [CELL_DETECTED; 4], [10., 1., 3., 1.]);
    roles.treated.push(usize::MAX);
    let result = assess(&t, &roles, t.mz[0], 0.001, t.rt[0], 0.5);
    assert_eq!(
        result.treated.last(),
        Some(&(usize::MAX, Cell::NotMeasured))
    );
    assert_eq!(result.decision, Decision::IncompleteTreatment);
}
