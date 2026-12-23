//! The ETKDG embedding of sci-form 3.3.0 with maths that gives the same bits on every platform (see MZLAB-CHANGES.md).
//! The embedding is chaotic: one different last bit of a sine moves the final coordinates by 1e-4 Å or more, or picks another conformer.

// The rest is upstream code, kept as it is so that it can be compared with the original.
#![allow(clippy::all)]

mod bounds;
mod conformer;
mod etkdg;
mod fm;
mod stereo;

pub use conformer::generate_3d_conformer;
