//! The chemical structure as a first-class record `mol/1` (docs/agenti/mol.md): atoms, Kekulé bonds, stereo elements with a status,
//! enhanced-stereo groups, and optional coordinate, id, property and region layers. Used by the readers and writers of this crate, the
//! substructure matcher (`SubQuery`) and the engines that need a molecule; it links nothing beyond serde and sha2.

mod aromatic;
mod canon;
mod canon_auto;
mod canon_kekule;
mod codec;
mod crippen;
mod crippen_tab;
mod cxsmiles;
pub mod delta;
mod descr;
mod drawing;
mod elements;
mod kekule;
mod layout;
/// Position of a new atom bonded to a placed one when none is given: one ideal bond length away in the free direction (`layout/free.rs`).
pub use layout::free_xy;
/// The layout's own sine, cosine and angle (no libm): the 2D drawing code of `mzlab-feat` uses them so its bytes match in the `.wasm`.
pub use layout::trig;
mod model;
mod molfile;
mod molfile_stereo;
mod molfile_v2000;
mod molfile_v3000;
mod molfile_write;
mod molfile_write_ez;
mod molfile_write_var;
mod pieces;
pub use molfile::{drawn_hydrogens, DrawnAtom};
pub use molfile_v2000::stated_hydrogens;
pub use molfile_write::fixed;
mod query;
mod renumber;
mod sites;
mod smiles;
mod smiles_parse;
mod smiles_stereo;
mod smiles_write;
mod sortm;
mod substruct;
mod transform;
mod transform_chain;
mod valence;
mod validate;

pub use canon::CAN_VERSION;
pub use codec::{hex, MolError};
pub use descr::Descriptors;
pub use drawing::{allowed_valences, has_valence_rules, Drawing, WedgeMark};
pub use elements::{atomic_number, is_element};
pub use model::{
    Atom, Bond, Cfg, Coords, GroupKind, Ids, Mol, Parity, Prop, Region, RegionKind, Status, Stereo,
    StereoGroup, Variable, FORMAT,
};
pub use query::{read_target, AtomTest, BondTest, SubQuery};
pub use sites::{Site, SitesOver};
pub use substruct::SubOptions;
pub use transform::{Evidence, TRegion, TSite, Transformation, TRANSFORMATION_FORMAT};
