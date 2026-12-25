//! The transition table of a triple quadrupole acquisition (SIM: Q1 only; MRM/SRM: Q1 > Q3) and its integration, the step `chrom.transitions@3`.
//! The table is a CSV the user edits (`table.rs`), each row matched to a chromatogram of each mzML at unit resolution (`traces.rs`), integrated inside
//! its RT window with `mzlab_core::peak1d::find_peak` and `peak1d::whole` (`agree.rs`: the same valley in all samples), or searched for candidate peaks when it has no RT yet (`text.rs`). Bytes in, text out: `flow run`
//! (`mzlab-cli`) and the browser module `flowtab` (`mzlab-feat-wasm`) both call `transitions_text`, so they write the same bytes.

mod agree;
mod gates;
mod route;
mod table;
mod text;
mod traces;
mod whole;

pub use route::route;
pub use table::{parse, to_csv, Row, HEADER};
pub use text::{
    channels_text, transitions_packed, transitions_text, transitions_text_of, Output, Settings,
};
pub(crate) use traces::channels_of;
pub use traces::{channels, Channel};

#[cfg(test)]
mod agree_tests;
#[cfg(test)]
mod segments_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod whole_tests;
#[cfg(test)]
mod window_tests;
