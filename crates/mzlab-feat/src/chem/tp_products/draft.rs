//! The parent with atoms and bonds changed, and the mass each atom of the product gained.

use crate::sortc::SortC;
use mzlab_core::elements;
use mzlab_mol::{Atom as RecAtom, Bond as RecBond, Mol as Record};

/// The parent being changed. Atoms are only marked as gone until `finish`, so every index stays that of the parent (new atoms come after).
#[derive(Clone)]
pub(super) struct Draft {
    atoms: Vec<RecAtom>,
    bonds: Vec<RecBond>,
    gone: Vec<bool>,
    /// The kept atom that answers for the mass of the atoms that left.
    keeper: Option<usize>,
}

impl Draft {
    pub(super) fn of(m: &Record) -> Draft {
        Draft {
            atoms: m.atoms.clone(),
            bonds: m.bonds.clone(),
            gone: vec![false; m.atoms.len()],
            keeper: None,
        }
    }

    pub(super) fn hydrogens(mut self, i: usize, by: i8) -> Draft {
        self.atoms[i].h = self.atoms[i].h.saturating_add_signed(by);
        self
    }

    pub(super) fn charge(mut self, i: usize, chg: i8) -> Draft {
        self.atoms[i].chg = chg;
        self
    }

    /// A new atom bound to `to`; it is the last one (`last`).
    pub(super) fn grow(mut self, to: usize, order: u8, el: &str, h: u8, chg: i8) -> Draft {
        let new = self.atoms.len() as u32;
        self.atoms.push(RecAtom {
            el: el.into(),
            iso: 0,
            chg,
            rad: 0,
            h,
        });
        self.gone.push(false);
        self.bonds.push(RecBond {
            a: to as u32,
            b: new,
            o: order,
        });
        self
    }

    pub(super) fn last(&self) -> usize {
        self.atoms.len() - 1
    }

    pub(super) fn join(mut self, a: usize, b: usize) -> Draft {
        self.bonds.push(RecBond {
            a: a.min(b) as u32,
            b: a.max(b) as u32,
            o: 1,
        });
        self
    }

    /// The order of the bond between `a` and `b`; 0 takes the bond away.
    pub(super) fn order(mut self, a: usize, b: usize, o: u8) -> Draft {
        let is = |x: &RecBond| {
            (x.a as usize, x.b as usize) == (a.min(b), a.max(b))
                || (x.b as usize, x.a as usize) == (a.min(b), a.max(b))
        };
        if o == 0 {
            self.bonds.retain(|x| !is(x));
        } else if let Some(x) = self.bonds.iter_mut().find(|x| is(x)) {
            x.o = o;
        }
        self
    }

    pub(super) fn drop(mut self, atoms: &[usize], keeper: usize) -> Draft {
        for &i in atoms {
            self.gone[i] = true;
        }
        self.keeper = Some(keeper);
        self
    }

    /// The record of the product and the mass each of its atoms gained.
    pub(super) fn finish(self, parent: &Record) -> Option<(Record, Vec<f64>)> {
        let h = elements::mass_of("H")?;
        let mass = |a: &RecAtom| elements::mass_of(&a.el).map(|m| m + f64::from(a.h) * h);
        let mut index = vec![u32::MAX; self.atoms.len()];
        let (mut atoms, mut gain, mut lost) = (vec![], vec![], 0.0);
        for (i, a) in self.atoms.iter().enumerate() {
            let before = parent.atoms.get(i).map_or(Some(0.0), mass)?;
            if self.gone[i] {
                lost += before;
                continue;
            }
            index[i] = atoms.len() as u32;
            atoms.push(a.clone());
            gain.push(mass(a)? - before);
        }
        if let Some(k) = self.keeper {
            gain[index[k] as usize] -= lost;
        }
        let mut bonds: Vec<RecBond> = self
            .bonds
            .iter()
            .map(|b| (index[b.a as usize], index[b.b as usize], b.o))
            .filter(|b| b.0 != u32::MAX && b.1 != u32::MAX)
            .map(|(a, b, o)| RecBond {
                a: a.min(b),
                b: a.max(b),
                o,
            })
            .collect();
        bonds.sortc_by_key(|b| (b.a, b.b));
        Some((Record::new(atoms, bonds, vec![], vec![]), gain))
    }
}
