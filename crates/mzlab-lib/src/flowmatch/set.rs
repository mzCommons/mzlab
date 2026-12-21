//! Several libraries searched as one by `table.match`: each file is opened on its own (`open_library`), the set searches all of them with shared
//! accumulators, and the same spectrum found in more than one file is one candidate (the duplicate groups of `libset`) that names the other files.

use super::{open_library, Cand, Lib, Named};
use crate::decoy::{best_scores_with, Best};
use crate::frag_tol::FragTol;
use crate::libset::LibSet;
use crate::search::{Hit, IdentityOpts, Query};
use mzlab_core::error::{Error, Result};

/// The libraries of a step: the set and the name of each file.
pub(crate) struct Libs {
    pub(crate) set: LibSet<Vec<u8>>,
    names: Vec<String>,
}

impl Libs {
    /// Opens every file (with `decoys` each entry gets its decoy). With more than one file the duplicates across them are found once, here.
    pub(crate) fn open(files: &[Named], decoys: bool) -> Result<Libs> {
        if files.is_empty() {
            return Err(Error::new("err.flow.match.library"));
        }
        let libs = files
            .iter()
            .map(|f| open_library(*f, decoys))
            .collect::<Result<Vec<_>>>()?;
        let mut set = LibSet::new(libs).map_err(|_| Error::new("err.flow.match.libraries"))?;
        if files.len() > 1 {
            let side = set
                .dedup()
                .map_err(|_| Error::new("err.flow.match.library"))?;
            set.attach_sidecar(&side.to_bytes());
        }
        Ok(Libs {
            set,
            names: files.iter().map(|f| f.0.to_string()).collect(),
        })
    }

    /// Whether the candidates name their file (more than one library).
    pub(crate) fn many(&self) -> bool {
        self.names.len() > 1
    }

    pub(crate) fn lib(&self, k: u16) -> &Lib {
        self.set.lib(k as usize).expect("library of a candidate")
    }

    pub(crate) fn name(&self, k: u16) -> &str {
        &self.names[k as usize]
    }

    /// The files other than its own that hold the spectrum of the candidate, in the order of the files.
    pub(crate) fn also_in(&self, c: &Cand) -> Vec<&str> {
        (0..self.names.len() as u16)
            .filter(|k| *k != c.lib && c.libs & (1 << k) != 0)
            .map(|k| self.name(k))
            .collect()
    }

    /// The best target and best decoy of a query over all the libraries (`best_scores_with` of each, the greater of the two).
    pub(crate) fn best(
        &self,
        q: &Query,
        o: &IdentityOpts,
        frag: FragTol,
        score: impl Fn(&Hit) -> f64,
    ) -> Result<Best> {
        let mut b = Best::default();
        for k in 0..self.names.len() as u16 {
            let r = best_scores_with(self.lib(k), q, o, frag, &score)
                .map_err(|_| Error::new("err.flow.match.library"))?;
            b.decoy = b.decoy.max(r.decoy);
            if r.index.is_some() && (b.index.is_none() || r.target > b.target) {
                b.target = r.target;
                b.index = r.index;
            }
        }
        Ok(b)
    }
}
