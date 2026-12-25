//! The 2D layout on the two synthetic sets of `tools/draw_quality.py` (tests/dati/draw_set_a.tsv, draw_set_b.tsv): every drawn
//! molecule survives `from_molfile(to_molfile(..))` with the same `mol/1` core, stereo included; defined double bonds are drawn as
//! written; pieces sit at least 1.5 bond lengths apart; the same input gives the same bytes; fixed atoms stay where they are.

use mzlab_mol::{Mol, Stereo};

fn rows(name: &str) -> Vec<(String, String)> {
    let p = format!("{}/../../tests/dati/{name}.tsv", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
    text.lines()
        .skip(1)
        .map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c[0].to_string(), c[1].to_string())
        })
        .collect()
}

fn drawn(smiles: &str) -> Mol {
    let mut m = Mol::from_smiles(smiles).unwrap_or_else(|e| panic!("{smiles}: {e}"));
    m.coords = Some(m.layout_2d());
    m
}

#[test]
fn every_drawn_molecule_reads_back_with_the_same_core() {
    let (mut n, mut bad) = (0, Vec::new());
    for set in ["draw_set_a", "draw_set_b"] {
        for (id, smi) in rows(set) {
            let m = drawn(&smi);
            let back =
                Mol::from_molfile(&m.to_molfile("")).unwrap_or_else(|e| panic!("{id} {smi}: {e}"));
            if back.core_json() != m.core_json() {
                bad.push(format!("{id} {smi}"));
            }
            n += 1;
        }
    }
    assert_eq!(n, 300);
    assert!(bad.is_empty(), "{} differ: {:#?}", bad.len(), bad);
}

#[test]
fn defined_double_bonds_come_out_as_written() {
    let mut defined = 0;
    for set in ["draw_set_a", "draw_set_b"] {
        for (id, smi) in rows(set) {
            let m = drawn(&smi);
            defined += m
                .stereo
                .iter()
                .filter(|s| matches!(s, Stereo::Db { .. }))
                .count();
            assert!(
                m.ez_mismatches().is_empty(),
                "{id} {smi}: {:?}",
                m.ez_mismatches()
            );
        }
    }
    assert!(
        defined >= 100,
        "only {defined} defined double bonds in the sets"
    );
}

#[test]
fn pieces_are_at_least_one_and_a_half_bonds_apart() {
    for (id, smi) in rows("draw_set_a") {
        let m = drawn(&smi);
        let xy = &m.coords.as_ref().map(|c| c.xy.clone()).unwrap_or_default();
        let pieces = m.layout_pieces();
        for (i, p) in pieces.iter().enumerate() {
            for q in &pieces[..i] {
                for &a in p {
                    for &b in q {
                        let d =
                            ((xy[a][0] - xy[b][0]).powi(2) + (xy[a][1] - xy[b][1]).powi(2)).sqrt();
                        assert!(d >= 1.5 * 1.5, "{id} {smi}: {d}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_layout_is_deterministic_and_keeps_fixed_atoms() {
    let m = Mol::from_smiles("CC(=O)Oc1ccccc1C(=O)O").unwrap();
    assert_eq!(m.layout_2d(), m.layout_2d());
    let mut fixed = vec![None; m.atoms.len()];
    fixed[0] = Some([10.0, 5.0]);
    fixed[1] = Some([11.5, 5.0]);
    let c = m.layout_2d_fixed(&fixed);
    assert_eq!(c.xy[0], vec![10.0, 5.0]);
    assert_eq!(c.xy[1], vec![11.5, 5.0]);
    let far =
        c.xy.iter()
            .map(|p| (p[0] - 10.0).hypot(p[1] - 5.0))
            .fold(0.0, f64::max);
    assert!(
        far < 20.0,
        "the rest is placed around the fixed atoms: {far}"
    );
}

/// Large molecules never hang: the cleaning stops at its fixed work budget (a count of steps, not a clock), so a 650-atom and a 1950-atom
/// molecule come back in seconds even in a debug build (before the budget they took 23 s and more than 300 s), with every atom placed.
#[test]
fn large_molecules_finish_within_the_work_budget() {
    let polyphenylene = |rings: usize| vec!["c1ccc(cc1)"; rings].join("-");
    let chain = "C".repeat(1900);
    let cases = [
        ("650 atoms", polyphenylene(108)),
        ("1950 atoms", polyphenylene(325)),
        ("1900-C chain", chain),
    ];
    for (name, smiles) in cases {
        let m = Mol::from_smiles(&smiles).unwrap();
        let t = std::time::Instant::now();
        let (c, _cut) = m.layout_2d_checked();
        let secs = t.elapsed().as_secs_f64();
        assert!(secs < 60.0, "{name}: {secs:.1} s");
        assert_eq!(c.xy.len(), m.atoms.len(), "{name}");
        assert!(c.xy.iter().flatten().all(|v| v.is_finite()), "{name}");
        // the same bytes twice, budget cut or not
        assert_eq!(c.xy, m.layout_2d_checked().0.xy, "{name}");
    }
}

/// The fixed-atom layout reports a cut the way `layout_2d_checked` does: same coordinates and flag as the plain one with no atom fixed,
/// and a cut for a molecule past the budget.
#[test]
fn the_fixed_layout_reports_the_budget_cut_too() {
    // a 451-atom chain of quaternary carbons crowds itself until the cleanup budget runs out
    let big = Mol::from_smiles(&format!("C{}", "C(C)(C)".repeat(150))).unwrap();
    let small = Mol::from_smiles("CCO").unwrap();
    for (m, want_cut) in [(&big, true), (&small, false)] {
        let none = vec![None; m.atoms.len()];
        let (c, cut) = m.layout_2d_fixed_checked(&none);
        assert_eq!(cut, want_cut);
        assert_eq!((c.xy.clone(), cut), {
            let (p, k) = m.layout_2d_checked();
            (p.xy, k)
        });
        assert_eq!(c.xy, m.layout_2d_fixed(&none).xy);
    }
}

/// Bicyclo[2.2.2]octane: three bridges between the same two bridgeheads; the third used to land on top of the second, now it crosses
/// the hexagon, so no two atoms share a place and the same bytes come back twice.
#[test]
fn bicyclo_octane_has_no_coincident_atoms() {
    let m = drawn("C1CC2CCC1CC2");
    let xy = &m.coords.as_ref().unwrap().xy;
    assert_eq!(xy, &drawn("C1CC2CCC1CC2").coords.unwrap().xy);
    for i in 0..xy.len() {
        for j in i + 1..xy.len() {
            let d = ((xy[i][0] - xy[j][0]).powi(2) + (xy[i][1] - xy[j][1]).powi(2)).sqrt();
            assert!(d > 0.5, "atoms {i} and {j} are {d:.3} A apart: {xy:?}");
        }
    }
}

/// Making room for a crowded group never turns it into the line of a defined double bond, where it lies on neither side.
#[test]
fn a_crowded_double_bond_keeps_its_ligands_off_its_line() {
    // an oxime ether between a loaded ring and an amide, and an ethylidene on a ring
    for smi in [
        r"CO/N=C(/C2=C(C=CC(=C2F)F)C(F)(F)F)\NC(=O)CC3=CC=CC=C3",
        r"C1CC1CO/N=C(/C2=C(C=CC(=C2F)F)C(F)(F)F)\NC(=O)CC3=CC=CC=C3",
        r"C/C=C\1/C(=O)N[C@H]([C@@H](C(=O)N[C@H](C(=O)N[C@H]([C@@H](C(=O)N[C@H](CCC(=O)N1C)C(=O)O)C)/C=C/C(=C/[C@H](C)[C@H](CC2=CC=CC=C2)OC)/C)CCCN=C(N)N)C)C(=O)O",
    ] {
        let m = drawn(smi);
        assert!(m.ez_mismatches().is_empty(), "{smi}");
        let xy = &m.coords.as_ref().unwrap().xy;
        let ends: Vec<(usize, usize)> = m
            .stereo
            .iter()
            .filter_map(|s| match s {
                Stereo::Db { a, b, .. } => Some((*a as usize, *b as usize)),
                _ => None,
            })
            .collect();
        assert!(!ends.is_empty(), "{smi}");
        for (at, far) in ends.into_iter().flat_map(|(a, b)| [(a, b), (b, a)]) {
            for bond in &m.bonds {
                let (x, y) = (bond.a as usize, bond.b as usize);
                let n = if x == at { y } else { x };
                if (x != at && y != at) || n == far {
                    continue;
                }
                let (u, v) = (
                    [xy[at][0] - xy[far][0], xy[at][1] - xy[far][1]],
                    [xy[n][0] - xy[at][0], xy[n][1] - xy[at][1]],
                );
                let side = (u[0] * v[1] - u[1] * v[0]) / u[0].hypot(u[1]) / v[0].hypot(v[1]);
                assert!(side.abs() > 0.35, "{smi}: atom {n} at {side:.2}");
            }
        }
    }
}
