//! One rule per kind of change: where it can act on the parent and what it makes of it. The same rules, written as reaction SMARTS, made the pairs of
//! standards the weights were fitted on.

use mzlab_mol::Mol as Record;

use super::draft::Draft;
use super::look::Look;
use crate::chem::graph::Mol;

/// Every way `kind` can act on the parent: the atom that names the position and the changed structure. Equivalent positions come out more than once.
pub(super) fn drafts(rec: &Record, m: &Mol, kind: &str) -> Vec<(usize, Draft)> {
    let k = Look(m);
    let mut out = vec![];
    for i in 0..m.atoms.len() {
        let d = || Draft::of(rec);
        let carbon = k.is(i, &["C"]);
        match kind {
            "aromatic_oh" | "aromatic_cl" | "aromatic_br" if carbon && k.arom(i) && k.h(i) == 1 => {
                let (el, h) = match kind {
                    "aromatic_oh" => ("O", 1),
                    "aromatic_cl" => ("Cl", 0),
                    _ => ("Br", 0),
                };
                out.push((i, d().hydrogens(i, -1).grow(i, 1, el, h, 0)));
            }
            "aliphatic_oh" if k.sp3(i) && k.h(i) > 0 => {
                out.push((i, d().hydrogens(i, -1).grow(i, 1, "O", 1, 0)));
            }
            "carbonyl" if k.sp3(i) && k.h(i) == 2 => {
                out.push((i, d().hydrogens(i, -2).grow(i, 2, "O", 0, 0)));
            }
            "methyl_cooh" if k.methyl(i) && k.near(i).all(|(j, _)| k.is(j, &["C"])) => {
                let d = d().hydrogens(i, -3).grow(i, 2, "O", 0, 0);
                out.push((i, d.grow(i, 1, "O", 1, 0)));
            }
            "n_oxide" | "s_oxide" | "sulfone" | "n_hydroxy" => {
                out.extend(oxidised(&k, i, kind, d).map(|d| (i, d)));
            }
            "demethyl" | "deethyl" | "deisopropyl" | "detertbutyl" => {
                out.extend(dealkyl(&k, i, kind, d).map(|d| (i, d)));
            }
            "dechloro_oh" | "defluoro_oh" | "debromo_oh" | "dechloro_h" | "debromo_h"
            | "amino_oh" | "decarboxylation" | "deamination" => {
                out.extend(replaced(&k, i, kind, d).map(|d| (i, d)));
            }
            "methyl_x" | "acetyl" | "sulfate" | "glucuronide" => {
                out.extend(conjugated(&k, i, kind, d).map(|d| (i, d)));
            }
            "hydration" | "nitrile_hydration" | "epoxide_opening" | "acyl_hydrolysis" => {
                out.extend(with_water(&k, i, kind, &d).into_iter().map(|d| (i, d)));
            }
            _ => out.extend(bond_changes(&k, i, kind, &d).into_iter().map(|d| (i, d))),
        }
    }
    out
}

fn oxidised(k: &Look, i: usize, kind: &str, d: impl Fn() -> Draft) -> Option<Draft> {
    let all = |n| k.heavy(i) == n && k.neutral(i);
    let single = || k.near(i).all(|x| x.1 == 1.0);
    let carbons = || k.near(i).filter(|x| k.is(x.0, &["C"])).count();
    match kind {
        "n_oxide" if k.is(i, &["N"]) && k.h(i) == 0 => {
            let acyl = |j: usize| {
                k.is(j, &["C", "S", "P"])
                    && !k.arom(j)
                    && k.double_to(j, &["O", "S", "N"]).is_some()
            };
            let amine = !k.arom(i)
                && all(3)
                && single()
                && !k.near(i).any(|(j, _)| acyl(j) || k.is(j, &["O"]));
            (amine || (k.arom(i) && all(2))).then(|| d().charge(i, 1).grow(i, 1, "O", 0, -1))
        }
        "s_oxide" if k.is(i, &["S"]) && !k.arom(i) && k.h(i) == 0 && all(2) => {
            (single() && carbons() == 2).then(|| d().grow(i, 2, "O", 0, 0))
        }
        "sulfone" if k.is(i, &["S"]) && !k.arom(i) && k.h(i) == 0 && all(3) => {
            (carbons() == 2 && k.double_to(i, &["O"]).is_some()).then(|| d().grow(i, 2, "O", 0, 0))
        }
        "n_hydroxy" if k.is(i, &["N"]) && !k.arom(i) && k.h(i) > 0 && k.neutral(i) => (single()
            && k.heavy(i) as u32 + k.h(i) == 3)
            .then(|| d().hydrogens(i, -1).grow(i, 1, "O", 1, 0)),
        _ => None,
    }
}

/// The alkyl group whose first carbon is `i` leaves the N, O or S that holds it.
fn dealkyl(k: &Look, i: usize, kind: &str, d: impl Fn() -> Draft) -> Option<Draft> {
    let methyls = match kind {
        "demethyl" => 0,
        "deethyl" => 1,
        "deisopropyl" => 2,
        _ => 3,
    };
    if !k.sp3(i) || k.h(i) != 3 - methyls {
        return None;
    }
    let hetero = k.near(i).find(|x| k.is(x.0, &["N", "O", "S"]))?.0;
    let mut group: Vec<usize> = k.near(i).map(|x| x.0).filter(|j| k.methyl(*j)).collect();
    if group.len() as u32 != methyls || k.heavy(i) as u32 != methyls + 1 {
        return None;
    }
    group.push(i);
    Some(d().hydrogens(hetero, 1).drop(&group, hetero))
}

/// A group that leaves for a hydroxyl, a carbonyl or a hydrogen; `i` is the atom that leaves, for a deamination the carbon.
fn replaced(k: &Look, i: usize, kind: &str, d: impl Fn() -> Draft) -> Option<Draft> {
    let only = || k.near(i).next().map(|x| x.0).filter(|_| k.heavy(i) == 1);
    let halogen = match kind {
        "dechloro_oh" | "dechloro_h" => "Cl",
        "defluoro_oh" => "F",
        "debromo_oh" | "debromo_h" => "Br",
        _ => "",
    };
    let swap = |c: usize| d().drop(&[i], c).grow(c, 1, "O", 1, 0);
    match kind {
        "dechloro_h" | "debromo_h" if k.is(i, &[halogen]) => only()
            .filter(|c| k.is(*c, &["C"]))
            .map(|c| d().hydrogens(c, 1).drop(&[i], c)),
        _ if !halogen.is_empty() && k.is(i, &[halogen]) => {
            only().filter(|c| k.is(*c, &["C"]) && k.arom(*c)).map(swap)
        }
        "amino_oh" if k.is(i, &["N"]) && !k.arom(i) && k.h(i) == 2 && k.neutral(i) => {
            only().filter(|c| k.is(*c, &["C"])).map(swap)
        }
        "decarboxylation" if k.is(i, &["C"]) && !k.arom(i) && k.heavy(i) == 3 => {
            let o = k.double_to(i, &["O"])?;
            let oh = k.near(i).find(|x| k.hydroxyl(x.0))?.0;
            let c = k.near(i).map(|x| x.0).find(|j| k.is(*j, &["C"]))?;
            Some(d().hydrogens(c, 1).drop(&[i, o, oh], c))
        }
        "deamination" if k.sp3(i) && (1..3).contains(&k.h(i)) => {
            let amine = |j: usize| k.is(j, &["N"]) && !k.arom(j) && k.h(j) == 2 && k.neutral(j);
            let n = k.near(i).map(|x| x.0).find(|j| amine(*j))?;
            Some(d().hydrogens(i, -1).drop(&[n], i).grow(i, 2, "O", 0, 0))
        }
        _ => None,
    }
}

/// A group added on the N, O or S with a hydrogen `i`.
fn conjugated(k: &Look, i: usize, kind: &str, d: impl Fn() -> Draft) -> Option<Draft> {
    let els: &[&str] = if kind == "methyl_x" {
        &["N", "O", "S"]
    } else {
        &["N", "O"]
    };
    let acid = matches!(kind, "acetyl" | "sulfate") && k.acyl_oxygen(i);
    if !k.is(i, els) || k.h(i) == 0 || !k.neutral(i) || acid {
        return None;
    }
    let d = d().hydrogens(i, -1);
    Some(match kind {
        "methyl_x" => d.grow(i, 1, "C", 3, 0),
        "acetyl" => {
            let d = d.grow(i, 1, "C", 0, 0);
            let c = d.last();
            d.grow(c, 2, "O", 0, 0).grow(c, 1, "C", 3, 0)
        }
        "sulfate" => {
            let d = d.grow(i, 1, "S", 0, 0);
            let s = d.last();
            let d = d.grow(s, 2, "O", 0, 0).grow(s, 2, "O", 0, 0);
            d.grow(s, 1, "O", 1, 0)
        }
        _ => {
            // the anomeric carbon, the ring oxygen, then C5 to C2 back to it; the acid sits on C5
            let d = d.grow(i, 1, "C", 1, 0);
            let c1 = d.last();
            let mut d = d.grow(c1, 1, "O", 0, 0);
            let ring_o = d.last();
            d = d.grow(ring_o, 1, "C", 1, 0);
            let c5 = d.last();
            d = d.grow(c5, 1, "C", 0, 0);
            let acid = d.last();
            d = d.grow(acid, 2, "O", 0, 0).grow(acid, 1, "O", 1, 0);
            let mut from = c5;
            for _ in 0..3 {
                d = d.grow(from, 1, "C", 1, 0);
                from = d.last();
                d = d.grow(from, 1, "O", 1, 0);
            }
            d.join(from, c1)
        }
    })
}

/// A carbon that is not aromatic.
fn open_carbon(k: &Look, i: usize) -> bool {
    k.is(i, &["C"]) && !k.arom(i)
}

/// The carbons `i` has a double bond to.
fn alkene<'a>(k: &'a Look, i: usize) -> impl Iterator<Item = usize> + 'a {
    let there = move |x: &(usize, f32)| x.1 == 2.0 && open_carbon(k, x.0);
    k.near(i).filter(there).map(|x| x.0)
}

/// The changes that sit on a bond without water: `i` is the atom that names it.
fn bond_changes(k: &Look, i: usize, kind: &str, d: &dyn Fn() -> Draft) -> Vec<Draft> {
    if !open_carbon(k, i) {
        return vec![];
    }
    let next = || k.near(i).map(|x| x.0).filter(|&j| k.sp3(j) && k.h(j) > 0);
    let oh = || k.near(i).map(|x| x.0).find(|j| k.hydroxyl(*j));
    match kind {
        "dehydro" if k.sp3(i) && k.h(i) > 0 => next()
            .filter(|j| *j > i)
            .map(|j| d().order(i, j, 2).hydrogens(i, -1).hydrogens(j, -1))
            .collect(),
        "alcohol_ox" if k.sp3(i) && k.h(i) > 0 => oh()
            .map(|o| d().order(i, o, 2).hydrogens(i, -1).hydrogens(o, -1))
            .into_iter()
            .collect(),
        "dehydration" if k.sp3(i) => oh().map_or(vec![], |o| {
            next()
                .map(|j| d().drop(&[o], i).order(i, j, 2).hydrogens(j, -1))
                .collect()
        }),
        "epoxide" => alkene(k, i)
            .filter(|j| *j > i)
            .map(|j| {
                let d = d().order(i, j, 1).grow(i, 1, "O", 0, 0);
                let o = d.last();
                d.join(j, o)
            })
            .collect(),
        "alkene_red" => alkene(k, i)
            .filter(|j| *j > i)
            .map(|j| d().order(i, j, 1).hydrogens(i, 1).hydrogens(j, 1))
            .collect(),
        "ketone_red" if k.near(i).filter(|x| k.is(x.0, &["C"])).count() == 2 => k
            .double_to(i, &["O"])
            .map(|o| d().order(i, o, 1).hydrogens(i, 1).hydrogens(o, 1))
            .into_iter()
            .collect(),
        _ => vec![],
    }
}

/// Water added to a double bond, a nitrile or a ring that opens; each carbon of an alkene comes in turn, so both orientations come out.
fn with_water(k: &Look, i: usize, kind: &str, d: &dyn Fn() -> Draft) -> Vec<Draft> {
    if !open_carbon(k, i) {
        return vec![];
    }
    match kind {
        "hydration" => alkene(k, i)
            .map(|j| {
                let d = d().order(i, j, 1).hydrogens(j, 1);
                d.grow(i, 1, "O", 1, 0)
            })
            .collect(),
        "nitrile_hydration" => k
            .near(i)
            .filter(|&(j, o)| o == 3.0 && k.is(j, &["N"]))
            .map(|(n, _)| {
                let d = d().order(i, n, 1).hydrogens(n, 2);
                d.grow(i, 2, "O", 0, 0)
            })
            .collect(),
        "epoxide_opening" => k
            .near(i)
            .filter(|x| k.is(x.0, &["O"]) && !k.arom(x.0))
            .filter(|x| {
                k.near(x.0)
                    .any(|y| y.0 != i && k.near(i).any(|z| z.0 == y.0))
            })
            .map(|(o, _)| {
                let d = d().order(i, o, 0).hydrogens(o, 1);
                d.grow(i, 1, "O", 1, 0)
            })
            .collect(),
        "acyl_hydrolysis" if k.double_to(i, &["O"]).is_some() => {
            let ring = k.0.ring_bonds();
            k.0.adj[i]
                .iter()
                .filter(|&&(j, b)| {
                    ring[b]
                        && k.0.bonds[b].order == 1.0
                        && k.is(j, &["N", "O"])
                        && !k.arom(j)
                        && k.neutral(j)
                })
                .map(|&(j, _)| {
                    let d = d().order(i, j, 0).hydrogens(j, 1);
                    d.grow(i, 1, "O", 1, 0)
                })
                .collect()
        }
        _ => vec![],
    }
}
