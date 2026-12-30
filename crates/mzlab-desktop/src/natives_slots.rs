//! The slots of `Nativi`: which sample of which dataset each one is, its reader and its `guscio` (see `natives.rs`).

use std::sync::Arc;

use mzlab_core::readers::Reader;
use mzlab_core::{readers_mzml, Error, Result};

use crate::natives::{Dataset, Nativi, Open, Src, OPEN, SHELLS};
use crate::store::Nat;

impl Nativi {
    /// Makes `slot` sample `nat.c` of the dataset `nat.ds`.
    pub(crate) fn attach(&mut self, slot: u32, nat: &Nat) {
        if self.slots.get(&slot) == Some(&(nat.ds.clone(), nat.c))
            && self.sets.contains_key(&nat.ds)
        {
            return;
        }
        self.forget(slot);
        self.sets.entry(nat.ds.clone()).or_insert_with(|| Dataset {
            members: nat.members.clone(),
            shape: nat.shape,
            l: None,
            used: 0,
        });
        self.slots.insert(slot, (nat.ds.clone(), nat.c));
    }

    pub(crate) fn is_native(&self, slot: u32) -> bool {
        self.slots.contains_key(&slot)
    }

    /// Forgets the slot; the dataset goes with its last slot.
    pub(crate) fn forget(&mut self, slot: u32) {
        if let Some((ds, _)) = self.slots.remove(&slot)
            && !self.slots.values().any(|(d, _)| *d == ds)
        {
            self.sets.remove(&ds);
            self.shells.retain(|(d, _), _| *d != ds);
            self.order.retain(|(d, _)| *d != ds);
        }
    }

    /// Forgets the slots below `base` (the ones of the session; the page's list keeps its own).
    pub(crate) fn forget_below(&mut self, base: u32) {
        let gone: Vec<u32> = self.slots.keys().copied().filter(|k| *k < base).collect();
        for k in gone {
            self.forget(k);
        }
    }

    pub(crate) fn clear(&mut self) {
        *self = Nativi::default();
    }

    /// Closes the least used reader when `OPEN` are open and `ds` has none.
    fn make_room(&mut self, ds: &str) {
        let open_now = self.sets.values().filter(|d| d.l.is_some()).count();
        if open_now >= OPEN
            && self.sets.get(ds).is_some_and(|d| d.l.is_none())
            && let Some(old) = self
                .sets
                .values_mut()
                .filter(|d| d.l.is_some())
                .min_by_key(|d| d.used)
        {
            old.l = None;
        }
    }

    /// The open reader of dataset `ds` (opened again when it was closed; the least used ones are closed beyond `OPEN`).
    pub(super) fn reader(&mut self, ds: &str) -> Result<&mut dyn Reader> {
        self.clock += 1;
        self.make_room(ds);
        let d = self
            .sets
            .get_mut(ds)
            .ok_or_else(|| Error::new("error.badIndex"))?;
        d.used = self.clock;
        // a stick put back or a network disk that answers again: the reader is opened afresh, else the file stays refused until the app is closed
        let lost = d.l.as_ref().and_then(Open::lost);
        if lost.is_some() {
            d.l = None;
        }
        if d.l.is_none() {
            d.l = Some(Open::new(&d.members, d.shape, None).map_err(|e| lost.unwrap_or(e))?);
        }
        match d.l.as_mut() {
            Some(o) => Ok(&mut *o.l.0),
            None => Err(Error::new("error.badIndex")),
        }
    }

    /// Keeps the `guscio` of a sample; the oldest leave so that all of them stay within `SHELLS`. A kept one is not replaced.
    fn keep_shell(&mut self, key: (String, usize), g: Arc<Vec<u8>>) {
        if self.shells.contains_key(&key) {
            return;
        }
        let mut held: usize = self.shells.values().map(|g| g.len()).sum();
        while held + g.len() > SHELLS {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            held -= self.shells.remove(&old).map_or(0, |g| g.len());
        }
        self.shells.insert(key.clone(), g);
        self.order.push_back(key);
    }

    /// The `guscio` and the reader its index build made ready for a sample of `ds` (`natives_warm.rs`).
    fn adopt_warm(&mut self, ds: &str) {
        let Some(d) = self.sets.get(ds) else {
            return;
        };
        let Some((c, g, l)) = crate::natives::warm::WARM.take(&d.members, d.shape) else {
            return;
        };
        self.keep_shell((ds.to_string(), c), g);
        if l.is_some() {
            self.make_room(ds);
            if let Some(d) = self.sets.get_mut(ds).filter(|d| d.l.is_none()) {
                d.l = l;
            }
        }
    }

    /// What the routes read for `slot` and its length; None when the slot is not a native sample.
    pub(crate) fn src(&mut self, slot: u32) -> Result<Option<(Src<'_>, u64)>> {
        let Some((ds, c)) = self.slots.get(&slot).cloned() else {
            return Ok(None);
        };
        self.adopt_warm(&ds);
        let key = (ds.clone(), c);
        let g = match self.shells.get(&key) {
            Some(g) => g.clone(),
            None => {
                let g = Arc::new(readers_mzml::guscio(self.reader(&ds)?, c)?);
                self.keep_shell(key, g.clone());
                g
            }
        };
        let len = g.len() as u64;
        let l = self.reader(&ds)?;
        Ok(Some((Src::Nat { g, l, c }, len)))
    }
}
