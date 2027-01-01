//! Cages and straight bonds in a drawing, where a saved molfile used to say something else than the molecule: atoms drawn on top of
//! each other, a wedge whose sign hung on the last decimal, and a double bond read from a hydrogen that lies along its own axis.

use mzlab_mol::{Cfg, Mol, Status, Stereo};

type Atoms = Vec<[f64; 2]>;
/// Bond: begin, end, order, stereo mark.
type Bonds = Vec<(usize, usize, u8, u8)>;

fn drawn(smiles: &str) -> (Atoms, Bonds) {
    let mut m = Mol::from_smiles(smiles).unwrap_or_else(|e| panic!("{smiles}: {e}"));
    m.coords = Some(m.layout_2d());
    let text = m.to_molfile("");
    let mut lines = text.lines().skip(3);
    let counts = lines.next().unwrap_or_default();
    let num = |s: &str| s.trim().parse::<usize>().unwrap_or_default();
    let (na, nb) = (num(&counts[..3]), num(&counts[3..6]));
    let atoms = (&mut lines)
        .take(na)
        .map(|l| {
            let c = |a: usize| l[a..a + 10].trim().parse::<f64>().unwrap_or(f64::NAN);
            [c(0), c(10)]
        })
        .collect();
    let bonds = lines
        .take(nb)
        .map(|l| {
            let f = |a: usize| num(&l[a..a + 3]);
            (f(0) - 1, f(3) - 1, f(6) as u8, f(9) as u8)
        })
        .collect();
    (atoms, bonds)
}

// adamantane (amantadine), a morphinan, strychnine and sparteine
const CAGES: [&str; 4] = [
    "NC12CC3CC(CC(C3)C1)C2",
    "CN1CC[C@]23[C@@H]4[C@H]1CC5=C2C(=C(C=C5)O)O[C@H]3[C@H](C=C4)O",
    "O=C1C[C@@H]2OCC=C3CN4CC[C@]56c7ccccc7N1[C@H]5[C@H]2[C@H]3C[C@H]46",
    "C1CCN2C[C@@H]3C[C@@H](CN4CCCC[C@H]34)[C@@H]2C1",
];

#[test]
fn no_atom_is_drawn_on_top_of_another() {
    for smi in CAGES {
        let (at, _) = drawn(smi);
        for i in 0..at.len() {
            for j in 0..i {
                let d = (at[i][0] - at[j][0]).hypot(at[i][1] - at[j][1]);
                assert!(d > 0.44, "{smi}: atoms {j} and {i} are {d:.3} A apart");
            }
        }
    }
}

#[test]
fn no_wedge_sits_on_the_stem_of_a_t() {
    for smi in CAGES {
        let (at, bonds) = drawn(smi);
        for &(c, n, _, mark) in &bonds {
            if mark != 1 && mark != 6 {
                continue;
            }
            let others: Vec<[f64; 2]> = bonds
                .iter()
                .filter_map(|&(a, b, _, _)| (a == c).then_some(b).or((b == c).then_some(a)))
                .filter(|&x| x != n)
                .map(|x| [at[x][0] - at[c][0], at[x][1] - at[c][1]])
                .collect();
            let [u, v] = others[..] else { continue };
            let angle = (u[0] * v[1] - u[1] * v[0])
                .atan2(u[0] * v[0] + u[1] * v[1])
                .to_degrees()
                .abs();
            assert!(angle < 174.0, "{smi}: wedge {c}-{n} across {angle:.2} deg");
        }
    }
}

#[test]
fn an_open_double_bond_stays_open_when_hydrogens_are_written() {
    // the layout can put a written hydrogen straight on along the bond; other programs still read the other substituent
    for smi in [
        "[H]C(=NN(C([H])([H])[H])C([H])([H])[H])C([H])=C([H])C([H])([H])[H]",
        "CC=CC=NN(C)C",
    ] {
        let (_, bonds) = drawn(smi);
        let doubles: Vec<u8> = bonds.iter().filter(|b| b.2 == 2).map(|b| b.3).collect();
        assert_eq!(doubles, [3, 3], "{smi}");
    }
}

#[test]
fn a_hydrogen_along_the_axis_does_not_hide_cis_or_trans() {
    // both carbons carry their methyl above the bond; the first also a hydrogen straight on, listed before its methyl
    let molfile = "\n\n\n  5  4  0  0  0  0  0  0  0  0999 V2000
    0.0000    0.0000    0.0000 C   0  0
    1.3000    0.0000    0.0000 C   0  0
   -1.3000    0.0000    0.0000 H   0  0
   -0.6500    1.1000    0.0000 C   0  0
    1.9500    1.1000    0.0000 C   0  0
  1  2  2  0
  1  3  1  0
  1  4  1  0
  2  5  1  0
M  END\n";
    let m = Mol::from_molfile(molfile).unwrap_or_else(|e| panic!("{e}"));
    let found = m.stereo.iter().any(|s| {
        matches!(
            s,
            Stereo::Db {
                refs: Some(r),
                cfg: Some(Cfg::Cis),
                status: Status::Defined,
                ..
            } if r.as_slice() == [3, 4]
        )
    });
    assert!(found, "{:?}", m.stereo);
}
