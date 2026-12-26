//! The ions of the families as rows of their own: which members, which roles, what is never added twice.

use super::*;
use crate::table::{ROLE_ADDUCT, ROLE_ISOTOPE};

/// A table of two files; each row is `(mz, rt, members)` with the members after the reference ion as `(mz, rt, role)`.
/// A row: m/z, RT and its members (m/z, RT, role).
type FamilyRow<'a> = (f64, f64, &'a [(f64, f32, u8)]);

fn family(rows: &[FamilyRow]) -> Aligned {
    let mut t = Aligned::with_capacity(2, rows.len());
    t.member_start.push(0);
    for (i, (mz, rt, members)) in rows.iter().enumerate() {
        t.mz.push(*mz);
        t.rt.push(*rt);
        t.area.extend([1.0 + i as f64, 2.0]);
        t.height.extend([1.0, 1.0]);
        t.apex_rt.extend([*rt as f32; 2]);
        t.width.extend([0.1, 0.1]);
        t.state.extend([1, 1]);
        t.member_mz.push(*mz);
        t.member_rt.push(*rt as f32);
        t.member_role.push(ROLE_M);
        for m in *members {
            t.member_mz.push(m.0);
            t.member_rt.push(m.1);
            t.member_role.push(m.2);
        }
        t.member_start.push(t.member_mz.len() as u32);
    }
    t
}

/// The same files, one row per ion.
fn per_ion(ions: &[(f64, f64)]) -> Aligned {
    let mut t = Aligned::with_capacity(2, ions.len());
    for (i, (mz, rt)) in ions.iter().enumerate() {
        t.mz.push(*mz);
        t.rt.push(*rt);
        t.area.extend([10.0 + i as f64, 20.0]);
        t.height.extend([1.0, 1.0]);
        t.apex_rt.extend([*rt as f32; 2]);
        t.width.extend([0.1, 0.1]);
        t.state.extend([1, 1]);
    }
    t
}

#[test]
fn a_fragment_a_molecule_and_an_undetermined_ion_become_rows_with_their_role() {
    let mut t = family(&[(
        300.1,
        5.0,
        &[
            (250.05, 5.01, ROLE_ISF),
            (280.07, 5.0, ROLE_M),
            (270.2, 5.02, ROLE_UNDETERMINED),
        ],
    )]);
    let ions = per_ion(&[(250.05, 5.01), (270.2, 5.02), (280.07, 5.0), (300.1, 5.0)]);
    let added = t.append_family_ions(&ions, 3.0, 0.05);
    assert_eq!(
        added.iter().map(|a| a.2).collect::<Vec<_>>(),
        [ROLE_ISF, ROLE_UNDETERMINED, ROLE_M]
    );
    assert_eq!(t.len(), 4);
    // the cells are the ones of the ion, not of its family; the new row holds its ion alone, with its role
    assert_eq!(t.area[2..4], [10.0, 20.0]);
    assert_eq!(t.members(1).len(), 1);
    assert_eq!(
        (t.mz[1], t.member_role[t.members(1).start]),
        (250.05, ROLE_ISF)
    );
}

#[test]
fn isotopologues_and_adducts_stay_where_they_are_and_a_row_is_never_added_twice() {
    let mut t = family(&[
        (
            300.1,
            5.0,
            &[
                (301.1, 5.0, ROLE_ISOTOPE),
                (322.1, 5.0, ROLE_ADDUCT),
                (250.05, 5.0, ROLE_ISF),
            ],
        ),
        // another row has the same fragment as a member: one row for the ion
        (400.2, 5.0, &[(250.05, 5.0, ROLE_ISF)]),
        // an ion that is a row already is not added
        (500.3, 6.0, &[(300.1, 5.0, ROLE_ISF)]),
    ]);
    let ions = per_ion(&[(250.05, 5.0), (300.1, 5.0), (301.1, 5.0), (322.1, 5.0)]);
    let added = t.append_family_ions(&ions, 3.0, 0.05);
    assert_eq!(added.len(), 1);
    assert_eq!(t.len(), 4);
    // a member that no ion of the table matches in RT is left alone
    let mut far = family(&[(300.1, 5.0, &[(250.05, 5.0, ROLE_ISF)])]);
    assert!(far
        .append_family_ions(&per_ion(&[(250.05, 5.5)]), 3.0, 0.05)
        .is_empty());
}

#[test]
fn a_table_per_ion_or_of_other_files_is_left_alone() {
    let ions = per_ion(&[(250.05, 5.0)]);
    let mut flat = per_ion(&[(300.1, 5.0)]);
    assert!(flat.append_family_ions(&ions, 3.0, 0.05).is_empty());
    let mut other = family(&[(300.1, 5.0, &[(250.05, 5.0, ROLE_ISF)])]);
    other.n_files = 3;
    assert!(other.append_family_ions(&ions, 3.0, 0.05).is_empty());
}
