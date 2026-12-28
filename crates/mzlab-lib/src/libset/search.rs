//! The searches of a `LibSet`: identity, analogs and open search over the libraries of a mask, fused into one ranked list.

use super::*;
use mzlab_picchi::sortc::SortC;

/// Which spectra may be a candidate (library, spectrum number): applied before the duplicates are grouped, so a group is represented by an admitted member.
pub type Keep<'a> = &'a dyn Fn(u16, u32) -> bool;

impl<S: Source> LibSet<S> {
    fn tag<T>(&self, lib: usize, hit: T, index: u32, mask: u16) -> SetHit<T> {
        let global = self.base[lib] as usize + index as usize;
        let (group, libs) = match &self.sidecar {
            Some(s) => (
                s.group.get(global).copied(),
                s.libs.get(global).copied().unwrap_or(0) & mask,
            ),
            None => (None, 1 << lib),
        };
        SetHit {
            lib: lib as u16,
            index,
            hit,
            group,
            libs,
        }
    }

    /// Fuses per-library hits: ordered by `cmp`, then library, then spectrum; one hit per duplicate group (the best), at most `top`.
    fn fuse<T: Clone>(
        &self,
        mut all: Vec<SetHit<T>>,
        top: usize,
        cmp: impl Fn(&T, &T) -> Ordering,
    ) -> Vec<SetHit<T>> {
        all.sortc_by(|a, b| {
            cmp(&a.hit, &b.hit)
                .then(a.lib.cmp(&b.lib))
                .then(a.index.cmp(&b.index))
        });
        let mut seen: std::collections::HashSet<u32> = std::collections::HashSet::new();
        all.retain(|h| h.group.is_none_or(|g| seen.insert(g)));
        all.truncate(top);
        all
    }

    fn selected(&self, mask: u16) -> impl Iterator<Item = usize> + '_ {
        (0..self.libs.len()).filter(move |k| mask & (1 << k) != 0)
    }

    /// Identity search in the libraries of the mask: the best `o.top` hits by entropy, a duplicate group once.
    pub fn identity(
        &self,
        q: &Query,
        o: &IdentityOpts,
        frag: FragTol,
        mask: u16,
    ) -> Result<Vec<SetHit<Hit>>> {
        self.identity_in(q, o, frag, mask, None, None)
    }

    /// `identity` over the spectra `keep` admits: the duplicate group is represented by its best admitted member.
    pub fn identity_where(
        &self,
        q: &Query,
        o: &IdentityOpts,
        frag: FragTol,
        mask: u16,
        keep: Keep,
    ) -> Result<Vec<SetHit<Hit>>> {
        self.identity_in(q, o, frag, mask, None, Some(keep))
    }

    /// Runs `f` on library `k`; when `lenient`, a damaged library (`Error::is_corrupt`) is noted in `bad` and gives nothing; any other error stops the search.
    /// When every library of the mask is damaged the first error is returned: a search is refused only when nothing usable is left.
    fn tolerant<T>(
        &self,
        lenient: bool,
        k: usize,
        bad: &mut Vec<u16>,
        first: &mut Option<Error>,
        f: impl FnOnce(&Library<S>) -> Result<Vec<T>>,
    ) -> Result<Vec<T>> {
        match f(&self.libs[k]) {
            Err(e) if lenient && e.is_corrupt() => {
                bad.push(k as u16);
                first.get_or_insert(e);
                Ok(Vec::new())
            }
            r => r,
        }
    }

    /// `identity` that drops a damaged library and lists it (index) in `damaged` instead of failing: the intact libraries still answer.
    pub fn identity_lenient(
        &self,
        q: &Query,
        o: &IdentityOpts,
        frag: FragTol,
        mask: u16,
        damaged: &mut Vec<u16>,
    ) -> Result<Vec<SetHit<Hit>>> {
        self.identity_in(q, o, frag, mask, Some(damaged), None)
    }

    fn identity_in(
        &self,
        q: &Query,
        o: &IdentityOpts,
        frag: FragTol,
        mask: u16,
        damaged: Option<&mut Vec<u16>>,
        keep: Option<Keep>,
    ) -> Result<Vec<SetHit<Hit>>> {
        let lenient = damaged.is_some();
        let mut all = Vec::new();
        let (mut bad, mut first) = (Vec::new(), None);
        for k in self.selected(mask) {
            for h in self.tolerant(lenient, k, &mut bad, &mut first, |l| {
                identity_with(l, q, o, frag)
            })? {
                let i = h.index;
                if keep.is_none_or(|f| f(k as u16, i)) {
                    all.push(self.tag(k, h, i, mask));
                }
            }
        }
        self.all_damaged(&bad, first, mask)?;
        if let Some(d) = damaged {
            d.extend(bad);
        }
        Ok(self.fuse(all, o.top.max(1), |a, b| {
            b.entropy
                .total_cmp(&a.entropy)
                .then(b.cosine.total_cmp(&a.cosine))
        }))
    }

    /// The first error when every library of the mask came out damaged in this search (nothing usable is left), else `Ok`.
    fn all_damaged(&self, bad: &[u16], first: Option<Error>, mask: u16) -> Result<()> {
        match first {
            Some(e) if bad.len() >= self.selected(mask).count() => Err(e),
            _ => Ok(()),
        }
    }

    /// Analogue search in the libraries of the mask (accumulators shared), best `o.top` by modified cosine.
    pub fn analogs(&self, q: &Query, o: &AnalogOpts, mask: u16) -> Result<Vec<SetHit<AnalogHit>>> {
        self.analogs_in(q, o, mask, None, None, false)
    }

    /// `analogs` over the spectra `keep` admits (see `identity_where`).
    pub fn analogs_where(
        &self,
        q: &Query,
        o: &AnalogOpts,
        mask: u16,
        keep: Keep,
    ) -> Result<Vec<SetHit<AnalogHit>>> {
        self.analogs_in(q, o, mask, None, Some(keep), false)
    }

    /// `analogs` that drops a damaged library and lists it in `damaged` (see `identity_lenient`).
    pub fn analogs_lenient(
        &self,
        q: &Query,
        o: &AnalogOpts,
        mask: u16,
        damaged: &mut Vec<u16>,
    ) -> Result<Vec<SetHit<AnalogHit>>> {
        self.analogs_in(q, o, mask, Some(damaged), None, false)
    }

    pub(crate) fn analogs_for_compounds(
        &self,
        q: &Query,
        o: &AnalogOpts,
        mask: u16,
        damaged: &mut Vec<u16>,
    ) -> Result<Vec<SetHit<AnalogHit>>> {
        self.analogs_in(q, o, mask, Some(damaged), None, true)
    }

    fn analogs_in(
        &self,
        q: &Query,
        o: &AnalogOpts,
        mask: u16,
        damaged: Option<&mut Vec<u16>>,
        keep: Option<Keep>,
        ties: bool,
    ) -> Result<Vec<SetHit<AnalogHit>>> {
        let lenient = damaged.is_some();
        let mut all = Vec::new();
        let (mut bad, mut first) = (Vec::new(), None);
        let mut acc = self.acc.borrow_mut();
        for k in self.selected(mask) {
            let admits = keep.map(|f| move |i: u32| f(k as u16, i));
            let admits = admits.as_ref().map(|f| f as &dyn Fn(u32) -> bool);
            let hits = self.tolerant(lenient, k, &mut bad, &mut first, |l| {
                if ties {
                    crate::search::analog_candidates(l, q, o, &mut acc, None, true)
                } else {
                    analogs_kept(l, q, o, &mut acc, admits)
                }
            })?;
            for h in hits {
                let i = h.index;
                all.push(self.tag(k, h, i, mask));
            }
        }
        self.all_damaged(&bad, first, mask)?;
        if let Some(d) = damaged {
            d.extend(bad);
        }
        Ok(self.fuse(all, o.top.max(1), |a, b| {
            b.mc.cosine.total_cmp(&a.mc.cosine)
        }))
    }

    /// Open / neutral-loss / hybrid search over the whole index of each library of the mask (spectra of polarity `pol`, 0 = any): the best `keep` by score.
    pub fn open(
        &self,
        q: &Query,
        mode: FlashMode,
        frag: FragTol,
        pol: i8,
        keep: usize,
        mask: u16,
    ) -> Result<Vec<SetHit<FlashScore>>> {
        let mut all = Vec::new();
        let mut acc = self.acc.borrow_mut();
        for k in self.selected(mask) {
            let lib = &self.libs[k];
            let ranges = lib.ranges(pol, f64::NEG_INFINITY, f64::INFINITY)?;
            for s in flash_top(lib, q, mode, frag, &ranges, &mut acc, Some(keep), |_| true)? {
                all.push(self.tag(k, s, s.index, mask));
            }
        }
        Ok(self.fuse(all, keep, |a, b| b.score.total_cmp(&a.score)))
    }
}
