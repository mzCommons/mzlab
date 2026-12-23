//! Build-time merging of duplicates (`BuildOpts::dedup`): a spectrum whose compound, polarity, charge, precursor (0.001) and six highest peaks (0.01 Da)
//! repeat one already added is left out, so a public package ships each measured spectrum once. The `libset` key plus charge, with the
//! normalised name standing in for a missing InChIKey; a spectrum with neither is always kept.
//! Only the native builder of the packages (CI, `--example build --dedup`) merges: in the `.wasm` the option keeps nothing apart, so the
//! libraries module stays under its cap (user imports never ask for it).
//! `BuildOpts::near_dup` replaces that rule by a looser one: a spectrum is left out when a spectrum of the same compound, polarity, charge and precursor (0.001)
//! already kept has an entropy similarity (0.01 Da window) of at least `NEAR_SIMILARITY` with it (an exact repeat scores about 1); the first one stays.
//! Two spectra of one compound that differ (another collision energy) both stay, even if their six highest peaks are the same ions.

use crate::spec::Spectrum;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::Dedup;

/// Entropy similarity from which two spectra of the same compound and precursor count as the same measurement.
#[cfg(not(target_arch = "wasm32"))]
pub const NEAR_SIMILARITY: f64 = 0.9;

/// The `.wasm` stand-in: never a repeat.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub(crate) struct Dedup;

#[cfg(target_arch = "wasm32")]
impl Dedup {
    pub(crate) fn new(_near: bool) -> Self {
        Dedup
    }
    pub(crate) fn repeats(&mut self, _s: &Spectrum, _rec: &[u8]) -> bool {
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Spectrum;
    use crate::clean::dequant_mz;
    use crate::format::INT_MAX;
    use crate::libinfo::inchikey14;
    use crate::libset::top_peaks_hash;
    use crate::scores::{pair_scores, Spec};
    use crate::util::{le_u16, le_u32};
    use std::collections::{HashMap, HashSet};

    /// Compound, polarity, charge and precursor.
    type Ion = (u64, i8, i8, i64);

    #[derive(Default)]
    pub(crate) struct Dedup {
        seen: HashSet<(Ion, u64)>,
        /// With `near_dup`: the spectra kept so far for each compound, polarity, charge and precursor.
        near: Option<HashMap<Ion, Vec<Spec>>>,
        mz: Vec<u32>,
        it: Vec<u16>,
    }

    impl Dedup {
        pub(crate) fn new(near: bool) -> Self {
            Dedup {
                near: near.then(HashMap::new),
                ..Dedup::default()
            }
        }

        /// `true` when `s` (with `rec`, its record as `record_into` wrote it) repeats a spectrum already seen.
        pub(crate) fn repeats(&mut self, s: &Spectrum, rec: &[u8]) -> bool {
            let who = match inchikey14(&s.meta.inchikey) {
                0 => name_hash(&s.meta.name),
                h => h,
            };
            if who == 0 {
                return false;
            }
            let n = le_u16(rec, 32) as usize;
            self.mz.clear();
            self.it.clear();
            for j in 0..n {
                self.mz.push(le_u32(rec, 34 + j * 6));
                self.it.push(le_u16(rec, 34 + j * 6 + 4));
            }
            let at = (who, s.pol, s.meta.charge, (s.prec * 1000.0).round() as i64);
            let Some(groups) = self.near.as_mut() else {
                let key = (at, top_peaks_hash(&self.mz, &self.it));
                return !self.seen.insert(key);
            };
            let spec = Spec {
                mz: self.mz.iter().map(|m| dequant_mz(*m)).collect(),
                it: self.it.iter().map(|v| *v as f64 / INT_MAX).collect(),
                prec: s.prec,
            };
            let kept = groups.entry(at).or_default();
            if kept
                .iter()
                .any(|k| pair_scores(&spec, k, 0.01).entropy >= super::NEAR_SIMILARITY)
            {
                return true;
            }
            kept.push(spec);
            false
        }
    }

    /// FNV-1a of the name in lower case with spaces collapsed; 0 for an empty name. The top bit keeps it apart from InChIKey hashes.
    fn name_hash(name: &str) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut any = false;
        for w in name.split_whitespace() {
            if any {
                h ^= b' ' as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
            any = true;
            for c in w.chars().flat_map(char::to_lowercase) {
                let mut b = [0u8; 4];
                for x in c.encode_utf8(&mut b).bytes() {
                    h ^= x as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        if any {
            h | 1 << 63
        } else {
            0
        }
    }
}
