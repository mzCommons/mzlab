//! Co-eluting synthetic ions with the same abundance profile across files.
//! Vary the adducts and measured charge while keeping correlation unambiguous.

use mzlab_feat::ionnet::{group, params_of, EdgeKind, Grouping, Params};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

fn pair(names: [&str; 2], polarity: i8, charges: [i8; 2]) -> (Params, Grouping) {
    sample(names, polarity, charges, 4)
}
fn sample(names: [&str; 2], polarity: i8, charges: [i8; 2], files: usize) -> (Params, Grouping) {
    let p = params_of(&[], polarity).unwrap().0;
    let g = profile(&p, names.map(|name| (name, MASS)), charges, files);
    (p, g)
}

// Invented neutral C19H32O6.
const MASS: f64 = 19.0 * 12.0 + 32.0 * 1.007_825 + 6.0 * 15.994_915;

fn profile<const N: usize>(
    p: &Params,
    rows: [(&str, f64); N],
    charges: [i8; N],
    files: usize,
) -> Grouping {
    let levels = [1.0e5, 3.0e5, 2.0e5, 5.0e5];
    let mut t = Aligned::with_capacity(files, N);
    for (name, mass) in rows {
        let scale = if name == "[M+2H]2+" { 0.001 } else { 1.0 };
        let ion = p.ions.iter().find(|i| i.name == name).unwrap();
        t.mz.push((mass + ion.shift) / f64::from(ion.z.unsigned_abs()));
        t.rt.push(3.2);
        for level in levels.into_iter().take(files) {
            let h = level * scale;
            t.area.push(h * 6.0);
            t.height.push(h as f32);
            t.apex_rt.push(3.2);
            t.width.push(0.08);
            t.state.push(CELL_DETECTED);
        }
    }
    t.meta.charge = charges.to_vec();
    let g = group(&t, p);
    assert_eq!(g.corr_group[0], g.corr_group[1]);
    g
}

fn assert_unnamed(g: &Grouping) {
    assert_eq!(g.ion, [None, None]);
    assert!(g.neutral.iter().all(|m| m.is_nan()));
}

fn assert_named(p: &Params, g: &Grouping, names: [&str; 2]) {
    assert_eq!(g.edges.len(), 1);
    assert_eq!(g.edges[0].kind, EdgeKind::Ion);
    for (index, name) in names.into_iter().enumerate() {
        assert_eq!(g.ion[index].map(|i| p.ions[i].name), Some(name));
    }
}

#[test]
fn a_ch2_gap_alone_does_not_identify_formate_and_acetate() {
    let (_, g) = pair(["[M+HCOO]-", "[M+CH3COO]-"], -1, [0, 0]);
    assert_unnamed(&g);
}

#[test]
fn a_doubly_protonated_and_potassium_pair_needs_charge_evidence() {
    let names = ["[M+2H]2+", "[M+K]+"];
    let (_, unknown) = pair(names, 1, [0, 0]);
    assert_unnamed(&unknown);
    let (p, measured) = pair(names, 1, [2, 1]);
    assert_named(&p, &measured, names);
}

#[test]
fn ammonium_and_proton_keep_the_ion_edge_with_an_ammonia_loss_note() {
    let names = ["[M+H]+", "[M+NH4]+"];
    let (p, g) = pair(names, 1, [0, 0]);
    assert_named(&p, &g, names);
    assert!(g.edges[0].note.contains("NH3"), "{}", g.edges[0].note);
}

#[test]
fn proton_and_sodium_keep_their_names_without_measured_charges() {
    let names = ["[M+H]+", "[M+Na]+"];
    let (p, g) = pair(names, 1, [0, 0]);
    assert_named(&p, &g, names);
}

#[test]
fn single_file_has_no_profile_to_support_a_multiple_charge() {
    for names in [["[M+K]+", "[M+2H]2+"], ["[M+CH3COO]-", "[M+HCOO]-"]] {
        let polarity = if names[0].ends_with('-') { -1 } else { 1 };
        assert_unnamed(&sample(names, polarity, [0, 0], 1).1);
    }
    let names = ["[M+NH4]+", "[M+H]+"];
    let (p, g) = sample(names, 1, [0, 0], 1);
    assert_named(&p, &g, names);
    assert!(g.edges[0].note.contains("NH3"));
}

#[test]
fn secondary_pair_loses_its_names_when_the_primary_votes_for_another_mass() {
    let p = params_of(&[], -1).unwrap().0;
    let shift = |name: &str| p.ions.iter().find(|i| i.name == name).unwrap().shift;
    // Row 2 is both deprotonated MASS and the formate adduct of the smaller neutral.
    let smaller = MASS + shift("[M-H]-") - shift("[M+HCOO]-");
    let rows = [
        ("[M+HCOO]-", MASS),
        ("[M+CH3COO]-", MASS),
        ("[M-H]-", MASS),
        ("[M-H]-", smaller),
        ("[M+Cl]-", smaller),
        ("[M+CH3COO]-", smaller),
    ];
    let g = profile(&p, rows, [0; 6], 4);
    assert_eq!(g.ion[2].map(|i| p.ions[i].name), Some("[M+HCOO]-"));
    assert_eq!(g.ion[3].map(|i| p.ions[i].name), Some("[M-H]-"));
    assert_eq!(g.ion[..2], [None, None]);
    assert!(g.neutral[..2].iter().all(|m| m.is_nan()));
    assert!(g
        .edges
        .iter()
        .all(|e| e.kind != EdgeKind::Ion || (e.a >= 2 && e.b >= 2)));
}
