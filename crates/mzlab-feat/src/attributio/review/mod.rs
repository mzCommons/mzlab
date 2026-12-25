//! The review of Attributio: spectral matching against libraries, library index, hit tables of the other tools and settings.

pub mod adduct;
pub mod alternatives;
pub mod auto2b;
pub mod bench;
pub mod bench_json;
pub mod evidence;
pub mod evidence_svg;
pub mod explain;
pub mod feature;
mod fields;
pub use crate::chem::fragmenter;
pub mod isotopes;
pub mod libraries;
pub mod losses;
pub mod matching;
pub mod proposal;
pub mod propose;
pub mod purity;
pub mod raw;
mod refs;
pub mod rtlogp;
pub mod rules;
pub mod save;
pub mod settings;
pub mod sources;
pub mod structures;
pub mod tsv;
pub mod view;
#[cfg(feature = "interp")]
pub mod window;
