//! What a `trasf/1` record can be asked after it exists: which stereo elements its centre touches, where an atom goes and comes from, the
//! composition of two steps of a chain (genitore → TP1 → TP2) and the rewriting of the map on the canonical order of the two records.

use crate::codec::MolError;
use crate::delta;
use crate::model::{Mol, Status, Stereo};
use crate::sortm::SortM;
use crate::sortm::SortedVec;
use crate::transform::{Evidence, TRegion, TSite, Transformation};

impl Stereo {
    /// The atoms that name the element: the centre of a tetrahedral one, both ends of a double bond.
    pub(crate) fn key_atoms(&self) -> Vec<u32> {
        match self {
            Stereo::Tetra { c, .. } => vec![*c],
            Stereo::Db { a, b, .. } => vec![*a, *b],
        }
    }

    pub(crate) fn is_defined(&self) -> bool {
        let status = match self {
            Stereo::Tetra { status, .. } | Stereo::Db { status, .. } => status,
        };
        *status == Status::Defined
    }
}

impl Transformation {
    /// The product atom a parent atom becomes (`None` if it is lost, or if the product is not known).
    pub fn product_atom(&self, parent_atom: u32) -> Option<u32> {
        self.map.get(parent_atom as usize).and_then(|m| m.1)
    }

    /// The parent atom a product atom comes from (`None` for an added atom).
    pub fn parent_atom(&self, product_atom: u32) -> Option<u32> {
        self.map
            .iter()
            .find(|m| m.1 == Some(product_atom))
            .map(|m| m.0)
    }

    /// Indices (into `parent.stereo`) of the stereo elements whose atoms are at the reaction centre: their configuration is not carried over.
    pub fn touched_stereo(&self, parent: &Mol) -> Vec<usize> {
        parent
            .stereo
            .iter()
            .enumerate()
            .filter(|(_, s)| s.key_atoms().iter().any(|a| self.centre.contains(a)))
            .map(|(k, _)| k)
            .collect()
    }

    /// The step after this one, as one step from the parent of `self` to the product of `next`. Both must have a product; an atom lost in either
    /// step is lost. Evidence is kept where it still names the same atoms (parent evidence of `self`, product evidence of `next`).
    pub fn compose(&self, next: &Transformation) -> Result<Transformation, MolError> {
        if self.product.is_none() || next.product.is_none() {
            return invalid("a chain is composed from certain products only");
        }
        if self.product.as_deref() != Some(next.parent.as_str()) {
            return invalid("the product of the first step is not the parent of the second");
        }
        let middle = self.map.iter().filter(|m| m.1.is_some()).count() + self.added.len();
        if middle != next.map.len() {
            return invalid("the two steps disagree on the size of the intermediate");
        }
        let map: Vec<(u32, Option<u32>)> = self
            .map
            .iter()
            .map(|&(a, b)| (a, b.and_then(|b| next.product_atom(b))))
            .collect();
        let size = next.map.iter().filter(|m| m.1.is_some()).count() + next.added.len();
        let hit: SortedVec<u32, ()> = map.iter().filter_map(|m| m.1).collect();
        let added: Vec<u32> = (0..size as u32).filter(|x| !hit.contains(x)).collect();
        let centre: Vec<u32> = (0..self.map.len() as u32)
            .filter(|a| {
                self.centre.contains(a)
                    || self
                        .product_atom(*a)
                        .is_some_and(|b| next.centre.contains(&b))
            })
            .collect();
        let both = |a: &str, b: &str| match (a.is_empty(), b.is_empty(), a == b) {
            (_, _, true) | (_, true, _) => a.to_string(),
            (true, _, _) => b.to_string(),
            _ => format!("{a} > {b}"),
        };
        let mut evidence: Vec<Evidence> = self
            .evidence
            .iter()
            .filter(|e| e.on == "parent")
            .cloned()
            .collect();
        evidence.extend(next.evidence.iter().filter(|e| e.on == "product").cloned());
        let out = Transformation {
            format: self.format.clone(),
            parent: self.parent.clone(),
            product: next.product.clone(),
            delta: delta::add(&self.delta, &next.delta)?,
            rule: both(&self.rule, &next.rule),
            rule_set: both(&self.rule_set, &next.rule_set),
            rule_version: both(&self.rule_version, &next.rule_version),
            map,
            added,
            centre,
            sites: Vec::new(),
            region: None,
            stereo_rule: self
                .stereo_rule
                .clone()
                .filter(|r| next.stereo_rule.as_ref() == Some(r)),
            level: next.level.clone(),
            evidence,
        };
        out.validate()?;
        Ok(out)
    }

    /// The same transformation written on the canonical order of its two records, with the hashes of the renumbered records. A molecule
    /// with a real symmetry has more than one canonical order, so of the writings the symmetry allows the smallest JSON is the one kept.
    pub fn canonical(
        &self,
        parent: &Mol,
        product: Option<&Mol>,
    ) -> Result<Transformation, MolError> {
        self.validate_against(parent, product)?;
        let po = parent.canonical_order();
        let qo = product.map(Mol::canonical_order);
        let pc = parent.in_order(&po);
        let qc = product.zip(qo.as_ref()).map(|(m, o)| m.in_order(o));
        let mut out = self.remapped(&po, qo.as_deref());
        out.parent = pc.core_hash_hex();
        out.product = qc.as_ref().map(Mol::core_hash_hex);
        let out = out.least_under_symmetry(&pc, qc.as_ref());
        out.validate()?;
        Ok(out)
    }

    /// The same record with the atoms of the parent moved by `p` and those of the product by `q` (the new index of every atom), every
    /// list in order again. The two hashes are carried over as they are: a permutation of a canonical record keeps its bytes.
    fn remapped(&self, p: &[u32], q: Option<&[u32]>) -> Transformation {
        let p = |a: u32| p[a as usize];
        let q = |b: u32| q.map_or(b, |o| o[b as usize]);
        let sorted = |mut v: Vec<u32>| {
            v.sortm();
            v
        };
        let on = |e: &Evidence| {
            let f: &dyn Fn(u32) -> u32 = if e.on == "product" { &q } else { &p };
            sorted(e.atoms.iter().map(|&a| f(a)).collect())
        };
        let mut map: Vec<(u32, Option<u32>)> =
            self.map.iter().map(|m| (p(m.0), m.1.map(q))).collect();
        map.sortm_by_key(|m| m.0);
        let mut out = Transformation {
            map,
            added: sorted(self.added.iter().map(|&b| q(b)).collect()),
            centre: sorted(self.centre.iter().map(|&a| p(a)).collect()),
            sites: self
                .sites
                .iter()
                .map(|s| TSite {
                    atom: p(s.atom),
                    p: s.p,
                })
                .collect(),
            region: self.region.as_ref().map(|r| TRegion {
                atoms: sorted(r.atoms.iter().map(|&a| p(a)).collect()),
                kind: r.kind,
            }),
            ..self.clone()
        };
        out.sites.sortm_by_key(|s| s.atom);
        out.evidence = self
            .evidence
            .iter()
            .map(|e| Evidence {
                atoms: on(e),
                ..e.clone()
            })
            .collect();
        out
    }

    /// Of the writings the symmetry of the two canonical records allows, the one with the smallest JSON. Every automorphism of a record
    /// leaves its bytes as they are, so each writing names the same two records and is as valid as this one; past `PAIRS` pairs the two
    /// groups are tried one after the other instead of together, which still depends on the records alone.
    fn least_under_symmetry(self, parent: &Mol, product: Option<&Mol>) -> Transformation {
        /// Pairs of automorphisms tried together at most.
        const PAIRS: usize = 4_096;
        let pa = parent.automorphisms();
        let qa: Vec<Option<Vec<u32>>> = match product {
            Some(m) => m.automorphisms().into_iter().map(Some).collect(),
            None => vec![None],
        };
        let least = |best: Transformation, moves: &[(&[u32], Option<&[u32]>)]| {
            let mut key = best.to_json();
            let mut out = best;
            for &(g, h) in moves {
                let next = out.remapped(g, h);
                let text = next.to_json();
                if text < key {
                    (key, out) = (text, next);
                }
            }
            out
        };
        let identity: Vec<u32> = (0..parent.atoms.len() as u32).collect();
        if pa.len().saturating_mul(qa.len()) <= PAIRS {
            let moves: Vec<(&[u32], Option<&[u32]>)> = pa
                .iter()
                .flat_map(|g| qa.iter().map(|h| (g.as_slice(), h.as_deref())))
                .collect();
            return least(self, &moves);
        }
        let first: Vec<(&[u32], Option<&[u32]>)> =
            pa.iter().map(|g| (g.as_slice(), None)).collect();
        let then: Vec<(&[u32], Option<&[u32]>)> = qa
            .iter()
            .map(|h| (identity.as_slice(), h.as_deref()))
            .collect();
        least(least(self, &first), &then)
    }
}

fn invalid<T>(what: impl Into<String>) -> Result<T, MolError> {
    Err(MolError::Invalid(format!("trasf/1: {}", what.into())))
}
