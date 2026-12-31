//! The MGF of FBMN: MSLEVEL=2 blocks only; of several blocks with the same FEATURE_ID the one with most peaks wins.

use super::delim::num;
use super::model::{Ms2, Table};
use mzlab_core::mgf_text;
use std::collections::HashMap;

pub struct Spectrum {
    pub mz: Vec<f64>,
    pub it: Vec<f64>,
    pub prec: Option<f64>,
    /// 1, -1 or 0 when the block does not say.
    pub pol: i32,
    pub merged: Option<f64>,
    pub ce: String,
}

/// The spectra by feature id (first appearance order), the number of blocks, of those that are not MS2 and of those not read whole.
pub struct Mgf {
    pub spectra: Vec<(String, Spectrum)>,
    pub blocks: usize,
    pub not_ms2: usize,
    pub partial: usize,
}

pub fn read_mgf(text: &str) -> Mgf {
    let mut out = Mgf {
        spectra: vec![],
        blocks: 0,
        not_ms2: 0,
        partial: 0,
    };
    let mut at: HashMap<String, usize> = HashMap::new();
    out.partial = mgf_text::read(text.as_bytes(), |b| {
        out.blocks += 1;
        if b.level() != 2 {
            out.not_ms2 += 1;
            return;
        }
        let Some(id) = b.get("FEATURE_ID").or_else(|| b.get("SCANS")) else {
            return;
        };
        if b.mz.is_empty() {
            return;
        }
        let id = id.to_string();
        let s = Spectrum {
            prec: b.header.precursor(),
            pol: b.header.polarity().into(),
            merged: b.get("MERGED_ACROSS_N_SAMPLES").and_then(num),
            ce: b.get("COLLISION_ENERGY").unwrap_or("").into(),
            mz: b.mz,
            it: b.it,
        };
        match at.get(&id) {
            Some(&i) if s.mz.len() > out.spectra[i].1.mz.len() => out.spectra[i].1 = s,
            Some(_) => {}
            None => {
                at.insert(id.clone(), out.spectra.len());
                out.spectra.push((id, s));
            }
        }
    });
    out
}

/// Puts the spectra on the features with the same id; the polarity comes from them when the table has none.
pub fn attach_ms2(t: &mut Table, mgf: &Mgf) -> usize {
    let mut n = 0;
    for (id, s) in &mgf.spectra {
        let Some(i) = t.feature(id) else { continue };
        let f = &mut t.features[i];
        f.ms2 = Some(Ms2 {
            mz: s.mz.clone(),
            it: s.it.clone(),
            extra: Some((s.prec, s.ce.clone())),
        });
        if let Some(m) = s.merged.filter(|m| *m != 0.0) {
            f.n_scans = Some(f.n_scans.unwrap_or(0.0).max(m));
        }
        if t.pol == 0 {
            t.pol = s.pol;
        }
        n += 1;
    }
    t.stat(
        "ms2",
        t.features.iter().filter(|f| f.ms2.is_some()).count() as f64,
    );
    t.stat("mgfBlocks", mgf.blocks as f64);
    t.stat("mgfNotMs2", mgf.not_ms2 as f64);
    n
}
