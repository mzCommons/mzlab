//! mzLab chemistry engine: 3D geometry from SMILES, GFN2-xTB with ALPB water and condensed Fukui functions (`reatt/1`) (`docs/agenti/reactivity.md`).

pub mod eht;
pub mod embed;
pub mod fixed;
pub mod flow;
mod fm;
pub mod fukui;
pub mod lengths;
pub mod minimize;
pub mod mol3d;
#[cfg(feature = "record")]
pub mod mol3d_record;
/// The table of typical pKa moved to `mzlab-feat` (the molkit `.wasm` carries it for the parent card); the path stays.
pub use mzlab_feat::chem::protomer;
pub mod react;
pub mod step;
pub mod view;
pub mod xtb;

pub use embed::{embed, Conf, DEFAULT_CONFORMERS};
pub use mol3d::Mol3d;
pub use react::{reactivity_json, ENGINE};
