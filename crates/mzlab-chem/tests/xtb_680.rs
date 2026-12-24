//! The fixed-geometry engine against native xTB 6.8.0 (official release), gas phase and ALPB water, every element the 3D gate accepts: charges, indices and
//! energies. Small molecules on purpose: a wrong radius or a wrong Born term shows most there. Data: `tools/xtb_fukui_reference.py`.

use mzlab_chem::fixed::fukui_fixed_json;
use mzlab_chem::xtb::{alpb, System, ELEMENTS};

const DATA: &str = include_str!("data/xtb_680.txt");

#[derive(Default)]
struct Case {
    name: &'static str,
    el: Vec<u8>,
    xyz: Vec<[f64; 3]>,
    /// charges of N, N-1 and N+1 electrons per atom, gas then water
    q: Vec<[f64; 6]>,
    energy: Vec<f64>,
}

fn cases() -> Vec<Case> {
    let mut all: Vec<Case> = Vec::new();
    for line in DATA.lines().filter(|l| !l.starts_with('#')) {
        let (kind, rest) = line.split_once(' ').unwrap();
        if kind == "case" {
            all.push(Case {
                name: rest,
                ..Case::default()
            });
            continue;
        }
        let v: Vec<f64> = rest
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        let c = all.last_mut().unwrap();
        if kind == "atom" {
            c.el.push(v[0] as u8);
            c.xyz.push([v[1], v[2], v[3]]);
            c.q.push(std::array::from_fn(|k| v[4 + k]));
        } else {
            c.energy = v;
        }
    }
    all
}

#[test]
fn charges_indices_and_energies_follow_xtb_in_gas_and_water() {
    let mut seen = std::collections::BTreeSet::new();
    for c in cases() {
        seen.extend(c.el.iter().copied());
        for (o, solvent) in [(0, None), (3, Some(&alpb::WATER))] {
            let sys = System::new(&c.el, &c.xyz, solvent).unwrap();
            let n = sys.solve(0, None).unwrap();
            let runs = [
                sys.solve(1, Some(&n.guess)).unwrap(),
                sys.solve(-1, Some(&n.guess)).unwrap(),
            ];
            let runs = [&n, &runs[0], &runs[1]];
            let at = format!("{} {}", c.name, if o == 0 { "gas" } else { "water" });
            assert!(runs.iter().all(|r| r.converged), "{at}");
            for (i, want) in c.q.iter().enumerate() {
                let (a, b): ([f64; 3], [f64; 3]) = (
                    std::array::from_fn(|k| runs[k].q[i]),
                    std::array::from_fn(|k| want[o + k]),
                );
                for k in 0..3 {
                    assert!(
                        (a[k] - b[k]).abs() < 6e-4,
                        "{at} atom {i} state {k}: charge {} against {}",
                        a[k],
                        b[k]
                    );
                }
                for (f, g) in [(a[0] - a[2], b[0] - b[2]), (a[1] - a[0], b[1] - b[0])] {
                    assert!((f - g).abs() < 5e-4, "{at} atom {i}: index {f} against {g}");
                }
            }
            // in water the surface term and the shift are left out: the same number for the three states
            let base = if o == 0 { 0.0 } else { n.energy - c.energy[o] };
            for (k, r) in runs.iter().enumerate() {
                let d = r.energy - c.energy[o + k] - base;
                assert!(d.abs() < 5e-5, "{at} state {k}: energy off by {d:.2e} Eh");
            }
        }
    }
    assert!(
        ELEMENTS.iter().all(|z| seen.contains(z)),
        "an element without a reference: {seen:?}"
    );
}

#[test]
fn an_element_without_radii_is_refused_and_silicon_has_its_symbol() {
    // boron has GFN2 parameters in sci-form but no radii here
    let e = fukui_fixed_json(&[5, 1], &[[0.0; 3], [0.0, 0.0, 1.2]], false).unwrap_err();
    assert_eq!(e.key, "error.chem.element");
    let c = cases().into_iter().find(|c| c.name == "tms").unwrap();
    let text = fukui_fixed_json(&c.el, &c.xyz, false).unwrap();
    assert!(text.contains("\"el\":\"Si\"") && !text.contains("\"el\":\"X\""));
}
