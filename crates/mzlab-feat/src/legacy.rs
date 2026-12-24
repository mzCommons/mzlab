//! The engine that mzFinder left to the Flow and to the feature tables: the low-resolution Dig (`lr`), its in-source fragments (`lrisf`) and the progress of
//! the steps, with the old paths of what now lives in `crate::finder_base`.

/// The old paths of the part of the engine that the interpretation reads, which lives in `crate::finder_base` so that `interp` does not depend on `legacy`.
pub use crate::finder_base::{edge, identity, ms2, sample, series, similarity};
/// The old path of the MSn tree, in `crate::finder_base` like the rest of what the interpretation reads.
#[cfg(feature = "chem")]
pub use crate::finder_base::{fragtree, msn};
/// The old path of the formula of the parent, which lives in `crate::parent_formula` so that `series_parent` does not depend on `legacy`.
pub use crate::parent_formula as formula;
pub mod lr;
pub mod lrisf;
pub mod progress;

pub use identity::{identity_graph, polarity_pairs};

/// The old path of `Res`, which lives in `crate::finder_base` with the modules that return it.
pub use crate::finder_base::Res;
