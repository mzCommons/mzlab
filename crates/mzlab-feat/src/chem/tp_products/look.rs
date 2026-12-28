//! What the rules ask of an atom, and the groups of a structure that do not last.

use crate::chem::graph::Mol;

/// What the rules below ask of an atom.
pub(super) struct Look<'a>(pub &'a Mol);

impl Look<'_> {
    pub(super) fn is(&self, i: usize, els: &[&str]) -> bool {
        els.contains(&self.0.atoms[i].el.as_str())
    }
    pub(super) fn h(&self, i: usize) -> u32 {
        self.0.atoms[i].h
    }
    pub(super) fn neutral(&self, i: usize) -> bool {
        self.0.atoms[i].charge == 0
    }
    pub(super) fn arom(&self, i: usize) -> bool {
        self.0.atoms[i].arom
    }
    pub(super) fn heavy(&self, i: usize) -> usize {
        self.0.adj[i].len()
    }
    /// Neighbours with the order of the bond.
    pub(super) fn near(&self, i: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.0.adj[i]
            .iter()
            .map(|&(j, k)| (j, self.0.bonds[k].order))
    }
    /// A carbon with four single bonds.
    pub(super) fn sp3(&self, i: usize) -> bool {
        self.0.sp3_c(i) && self.heavy(i) as u32 + self.h(i) == 4
    }
    pub(super) fn methyl(&self, i: usize) -> bool {
        self.sp3(i) && self.h(i) == 3
    }
    /// A double bond to one of `els`.
    pub(super) fn double_to(&self, i: usize, els: &[&str]) -> Option<usize> {
        self.near(i)
            .find(|&(j, o)| o == 2.0 && self.is(j, els))
            .map(|x| x.0)
    }
    /// The hydroxyls (or thiols) on an atom, not those of charge.
    pub(super) fn hydroxyl(&self, i: usize) -> bool {
        self.is(i, &["O"]) && self.h(i) == 1 && self.heavy(i) == 1 && self.neutral(i)
    }
    /// The oxygen of an acid or an ester: an aliphatic carbonyl carbon next to it.
    pub(super) fn acyl_oxygen(&self, i: usize) -> bool {
        self.is(i, &["O"])
            && self.near(i).any(|(j, _)| {
                self.is(j, &["C"]) && !self.arom(j) && self.double_to(j, &["O"]).is_some()
            })
    }
}

/// How many groups of the structure fall apart or rearrange on their own: a hydroxyl on a carbon that already holds a basic nitrogen or an oxygen,
/// an enol, an enamine that no carbonyl or ring holds in place.
pub(super) fn weak_groups(m: &Mol) -> usize {
    let k = Look(m);
    let mut n = 0;
    let plain_n = |i: usize| k.is(i, &["N"]) && !k.arom(i) && k.heavy(i) as u32 + k.h(i) == 3;
    let on_ring = |i: usize| k.near(i).any(|x| k.is(x.0, &["C"]) && k.arom(x.0));
    let acyl = |i: usize, els: &[&str], to: &[&str]| {
        k.near(i)
            .any(|x| k.is(x.0, els) && !k.arom(x.0) && k.double_to(x.0, to).is_some())
    };
    for i in 0..m.atoms.len() {
        if !k.is(i, &["C"]) || k.arom(i) {
            continue;
        }
        let near: Vec<usize> = k.near(i).map(|x| x.0).collect();
        let oh = near.iter().filter(|j| k.hydroxyl(**j)).count();
        if k.sp3(i) {
            let basic = |j: usize| {
                plain_n(j)
                    && !acyl(j, &["C", "S", "P"], &["O", "S"])
                    && !on_ring(j)
                    && !k.near(j).any(|x| k.is(x.0, &["N"]))
            };
            n += oh * near.iter().filter(|j| basic(**j)).count();
            let oxygens = near
                .iter()
                .filter(|j| k.is(**j, &["O"]) && k.heavy(**j) as u32 + k.h(**j) == 2)
                .count();
            // pairs of oxygens with at least one hydroxyl
            let others = oxygens - oh;
            n += oh * others + oh * oh.saturating_sub(1) / 2;
            continue;
        }
        let vinyl = k.heavy(i) as u32 + k.h(i) == 3;
        let Some(other) = k.double_to(i, &["C"]).filter(|j| !k.arom(*j) && vinyl) else {
            continue;
        };
        n += oh;
        let held = k
            .near(other)
            .any(|x| k.is(x.0, &["C"]) && !k.arom(x.0) && k.double_to(x.0, &["O"]).is_some());
        let open = |j: usize| plain_n(j) && !acyl(j, &["C", "S"], &["O"]) && !on_ring(j) && !held;
        n += near.iter().filter(|j| open(**j)).count();
    }
    n
}
