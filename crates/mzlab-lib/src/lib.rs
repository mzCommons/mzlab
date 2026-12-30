//! mzLab spectral libraries (pure Rust, no `unsafe`): parsers, the `.mzlib` format, Flash-style indexes and scores.
#![forbid(unsafe_code)]

pub mod build;
pub mod clean;
pub mod codec;
pub mod compound;
pub mod contrib;
pub mod decoy;
pub mod energy;
pub mod error;
pub mod evidence_scope;
mod fast_ln;
#[cfg(feature = "flow")]
pub mod find;
pub mod flash;
mod flash_resolve;
#[cfg(feature = "flow")]
pub mod flowmatch;
pub mod format;
pub mod frag_tol;
pub mod import;
pub mod inchikey;
pub mod io;
pub mod isofold;
pub mod libinfo;
pub mod libmatch_req;
pub mod libset;
#[cfg(feature = "flow")]
pub mod manifest;
pub mod matchres;
#[cfg(feature = "flow")]
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod mspedit;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod parse;
pub mod pick;
pub mod prep;
pub mod preset;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod read;
pub mod scores;
pub mod search;
pub mod sha256;
pub mod spec;
#[cfg(feature = "flow")]
pub mod speccmp;
#[cfg(feature = "flow")]
pub mod specexport;
#[cfg(feature = "flow")]
pub mod specresid;
pub mod stein;
pub mod topk;
pub mod transport;
pub mod util;

pub use error::{Error, Result};
