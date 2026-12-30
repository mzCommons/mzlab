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

    /// Inserts a shell while keeping total held shell bytes within `SHELLS` (FIFO eviction).
    pub(crate) fn store_shell(&mut self, key: (String, usize), g: Arc<Vec<u8>>) {
        if self.shells.contains_key(&key) {
            return;
        }
        let mut held: usize = self.shells.values().map(|s| s.len()).sum();
        while held + g.len() > SHELLS {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            held -= self.shells.remove(&old).map_or(0, |s| s.len());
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
        self.store_shell((ds.to_string(), c), g);
        if l.is_some() {
            self.clock += 1;
            self.make_room(ds);
            if let Some(d) = self.sets.get_mut(ds).filter(|d| d.l.is_none()) {
                d.used = self.clock;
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
                self.store_shell(key, g.clone());
                g
            }
        };
        let len = g.len() as u64;
        let l = self.reader(&ds)?;
        Ok(Some((Src::Nat { g, l, c }, len)))
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;
    use crate::engine::State;
    use crate::rpc::LR_BASE;
    use serde_json::json;

    #[test]
    fn store_shell_enforces_shells_cap_fifo() {
        let mut nat = Nativi::default();
        let chunk = 5 << 20;
        for i in 0..10 {
            nat.store_shell((format!("ds{i}"), 0), Arc::new(vec![i as u8; chunk]));
        }
        let held: usize = nat.shells.values().map(|s| s.len()).sum();
        assert!(held <= SHELLS, "held {held} > SHELLS {SHELLS}");
        assert_eq!(nat.shells.len(), 6);
        assert!(!nat.shells.contains_key(&("ds0".into(), 0)));
        assert!(nat.shells.contains_key(&("ds9".into(), 0)));
        // Re-inserting an existing key is a no-op and never duplicates `order`.
        nat.store_shell(("ds9".into(), 0), Arc::new(vec![9u8; chunk]));
        assert_eq!(nat.order.len(), nat.shells.len());
    }

    #[test]
    fn close_reset_remove_and_clear_release_engine_maps() {
        let st = State::new();
        let dir = std::env::temp_dir().join(format!("mzlab-ag-mem-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        st.set_data_folder(dir.join("data"));
        let _ = st.set_index_folder(dir.join("idx"));
        {
            let mut eng = st.eng.lock().unwrap();
            eng.sources.insert(1, (10, (1, 1)));
            eng.sources.insert(2, (11, (1, 1)));
            eng.sources.insert(LR_BASE + 1, (20, (1, 1)));
            eng.sources.insert(LR_BASE + 2, (21, (1, 1)));
            eng.lr_slot.insert("a.mzML".into(), LR_BASE + 1);
            eng.lr_slot.insert("b.mzML".into(), LR_BASE + 2);
        }
        st.rpc("close", &json!({"slot": 1}), &[]).unwrap();
        assert!(!st.eng.lock().unwrap().sources.contains_key(&1));
        assert!(st.eng.lock().unwrap().sources.contains_key(&2));

        st.rpc("reset", &json!({}), &[]).unwrap();
        {
            let eng = st.eng.lock().unwrap();
            assert!(!eng.sources.contains_key(&2));
            assert!(eng.sources.contains_key(&(LR_BASE + 1)));
        }

        st.rpc("lr_remove", &json!({"name": "a.mzML"}), &[])
            .unwrap();
        {
            let eng = st.eng.lock().unwrap();
            assert!(!eng.lr_slot.contains_key("a.mzML"));
            assert!(!eng.sources.contains_key(&(LR_BASE + 1)));
            assert!(eng.sources.contains_key(&(LR_BASE + 2)));
        }

        st.rpc("lr_clear", &json!({}), &[]).unwrap();
        {
            let eng = st.eng.lock().unwrap();
            assert!(eng.sources.is_empty());
            assert!(eng.lr_slot.is_empty());
            assert!(eng.wiff_docs.is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
