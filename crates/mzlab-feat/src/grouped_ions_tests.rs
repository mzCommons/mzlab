//! The ions grouped under a product: their areas come from the table per ion, the adduct is named by the m/z step, the reference ion stands for the row.

use super::*;
use crate::table::{ROLE_ADDUCT, ROLE_ISOTOPE, ROLE_M};
use crate::tp::{FitCandidate, ST_PARENT, ST_TP};
use mzlab_core::json::parse;

/// A row: m/z, RT and its members after the reference ion (m/z, RT, role).
type FamilyRow<'a> = (f64, f32, &'a [(f64, f32, u8)]);

/// Row 0 is the parent alone; row 1 a product with its isotopologue and its sodium adduct (reference ion first).
fn family() -> Aligned {
    let mut t = Aligned::with_capacity(2, 2);
    t.member_start.push(0);
    let rows: [FamilyRow; 2] = [
        (200.1, 5.0, &[]),
        (
            300.2,
            6.0,
            &[(301.2034, 6.0, ROLE_ISOTOPE), (322.1819, 6.01, ROLE_ADDUCT)],
        ),
    ];
    for (i, (mz, rt, members)) in rows.iter().enumerate() {
        t.mz.push(*mz);
        t.rt.push(f64::from(*rt));
        t.area.extend([100.0 * (i + 1) as f64, 50.0]);
        t.height.extend([1.0, 1.0]);
        t.apex_rt.extend([*rt; 2]);
        t.width.extend([0.1, 0.1]);
        t.state.extend([1, 1]);
        t.member_mz.push(*mz);
        t.member_rt.push(*rt);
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

fn per_ion() -> Aligned {
    let mut t = Aligned::with_capacity(2, 4);
    for (mz, rt, a) in [
        (200.1, 5.0, 100.0),
        (300.2, 6.0, 200.0),
        (301.2034, 6.0, 60.0),
        (322.1819, 6.01, 30.0),
    ] {
        t.mz.push(mz);
        t.rt.push(rt);
        t.area.extend([a, a / 2.0]);
        t.height.extend([1.0, 1.0]);
        t.apex_rt.extend([rt as f32; 2]);
        t.width.extend([0.1, 0.1]);
        t.state.extend([1, 1]);
    }
    t
}

fn block() -> TpBlock {
    TpBlock {
        status: vec![ST_PARENT, ST_TP],
        notes: vec![0; 2],
        via: vec![0; 2],
        kinship: vec![0; 2],
        parent_row: 0,
        ..TpBlock::default()
    }
}

#[test]
fn a_product_lists_its_ions_with_their_areas_and_names_the_adduct() {
    let (t, ions) = (family(), per_ion());
    let mut b = block();
    b.add_grouped_ions(&t, Some(&ions), 1, (3.0, 0.05));
    // the parent has one ion: nothing to list
    assert!(b.ions_of(0).is_empty());
    let list = b.ions_of(1);
    assert_eq!(list.len(), 3);
    assert_eq!(
        list.iter().map(|x| x.main).collect::<Vec<_>>(),
        [true, false, false]
    );
    // the reference ion has the area of the row, the others the one of their ion in the table per ion
    assert_eq!(
        list.iter().map(|x| x.area).collect::<Vec<_>>(),
        [Some(200.0), Some(60.0), Some(30.0)]
    );
    assert_eq!(
        list.iter().map(|x| x.adduct.as_deref()).collect::<Vec<_>>(),
        [Some("[M+H]+"), None, Some("[M+Na]+")]
    );
}

#[test]
fn without_a_table_per_ion_only_the_reference_ion_has_an_area() {
    let t = family();
    let mut b = block();
    b.add_grouped_ions(&t, None, 1, (3.0, 0.05));
    let areas: Vec<_> = b.ions_of(1).iter().map(|x| x.area).collect();
    assert_eq!(areas, [Some(200.0), None, None]);
}

#[test]
fn a_parent_that_is_a_member_of_its_row_is_represented_by_its_own_ion() {
    let t = family();
    let mut b = block();
    b.status = vec![ST_TP, ST_PARENT];
    b.parent_row = 1;
    b.parent_mz = Some(322.1819);
    b.add_grouped_ions(&t, None, 1, (3.0, 0.05));
    let main: Vec<f64> = b
        .ions_of(1)
        .iter()
        .filter(|x| x.main)
        .map(|x| x.mz)
        .collect();
    assert_eq!(main, [322.1819]);
}

#[test]
fn the_list_survives_the_meta_and_a_block_without_it_has_no_key() {
    let (t, ions) = (family(), per_ion());
    let mut b = block();
    assert!(!b.meta_json().contains("\"ions\""));
    b.add_grouped_ions(&t, Some(&ions), 1, (3.0, 0.05));
    let text = b.meta_json();
    let back = TpBlock::from_meta(&parse(text.as_bytes()).unwrap());
    assert_eq!(back.ions.len(), 1);
    assert_eq!(back.ions[0].0, 1);
    assert_eq!(back.ions[0].1, b.ions[0].1);
}

/// A table per ion: row 1 is a product as [M+H]+, row 2 the same compound as [M+Na]+ that `tp::score` joined into it.
fn joined_rows() -> (Aligned, TpBlock) {
    let mut t = Aligned::with_capacity(2, 3);
    for (mz, rt, a) in [
        (200.1, 5.0, 10.0),
        (300.2, 6.0, 200.0),
        (322.1819, 6.01, 30.0),
    ] {
        t.mz.push(mz);
        t.rt.push(rt);
        t.area.extend([a, a / 2.0]);
        t.height.extend([1.0, 1.0]);
        t.apex_rt.extend([rt as f32; 2]);
        t.width.extend([0.1, 0.1]);
        t.state.extend([1, 1]);
    }
    let read_as = |adduct: Option<&str>| FitCandidate {
        neutral_formula: "C10H12O3".into(),
        ion_formula: String::new(),
        ppm: 0.0,
        element_fit: 1.0,
        ms2_explained: None,
        isotope_fit: None,
        total: 1.0,
        ranked: Some(crate::tp_block::Ranked {
            adduct: adduct.map(str::to_string),
            ..Default::default()
        }),
    };
    let mut b = block();
    b.status = vec![ST_PARENT, ST_TP, crate::tp::ST_UNEXPLAINED];
    b.notes = vec![0; 3];
    b.via = vec![0; 3];
    b.kinship = vec![0; 3];
    b.fit_candidates = vec![
        (1, vec![read_as(None)]),
        (2, vec![read_as(Some("[M+Na]+"))]),
    ];
    b.joins = vec![(2, 1)];
    (t, b)
}

#[test]
fn a_row_joined_as_another_adduct_is_an_ion_of_the_row_it_joined_with_its_own_area() {
    let (t, mut b) = joined_rows();
    b.add_grouped_ions(&t, None, 1, (3.0, 0.05));
    assert!(b.ions_of(0).is_empty() && b.ions_of(2).is_empty());
    let list = b.ions_of(1);
    assert_eq!(list.len(), 2);
    assert_eq!(
        list.iter().map(|x| x.adduct.as_deref()).collect::<Vec<_>>(),
        [Some("[M+H]+"), Some("[M+Na]+")]
    );
    assert_eq!(
        list.iter().map(|x| (x.area, x.main)).collect::<Vec<_>>(),
        [(Some(200.0), true), (Some(30.0), false)]
    );
    // read once: the list is what is stored
    assert!(b.joins.is_empty());
}
