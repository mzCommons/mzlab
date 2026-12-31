//! Chemistry from a structure. Not used by the engine of the proofs: it lives in a `.wasm` of its own (`crates/mzlab-mol-wasm`), loaded when
//! the user gives the SMILES of the parent.

pub mod analysis;
mod aromatic_h;
mod atom_block;
pub mod breaks;
#[cfg(feature = "check")]
pub mod card_draw;
#[cfg(feature = "check")]
pub mod check;
#[cfg(feature = "check")]
pub mod cip;
#[cfg(feature = "check")]
mod cip_drawing;
#[cfg(feature = "check")]
mod cip_rank;
pub mod cut;
#[cfg(feature = "check")]
pub mod descriptors;
#[cfg(feature = "check")]
pub mod draw;
#[cfg(feature = "check")]
mod draw_build;
#[cfg(feature = "check")]
mod draw_cip;
#[cfg(feature = "check")]
mod draw_db;
#[cfg(feature = "check")]
pub mod draw_file;
#[cfg(feature = "check")]
mod draw_font;
#[cfg(feature = "check")]
mod draw_hl;
#[cfg(feature = "check")]
mod draw_label;
#[cfg(feature = "check")]
mod draw_png;
#[cfg(feature = "check")]
mod draw_spec;
#[cfg(feature = "check")]
mod draw_svg;
#[cfg(feature = "check")]
mod edit;
#[cfg(feature = "check")]
mod edit_end;
#[cfg(feature = "check")]
mod edit_group;
#[cfg(feature = "check")]
mod edit_ids;
#[cfg(feature = "check")]
mod edit_op;
#[cfg(feature = "check")]
mod edit_set;
#[cfg(feature = "check")]
mod edit_sprout;
#[cfg(feature = "check")]
mod edit_xy;
pub mod fragment_tree;
pub mod fragmenter;
pub mod fragments;
mod fukui;
#[cfg(feature = "check")]
pub mod fukui_3d;
#[cfg(feature = "check")]
mod fukui_3d_chem;
#[cfg(feature = "check")]
mod fukui_drawn;
#[cfg(test)]
mod fukui_reference;
pub mod graph;
#[cfg(any(feature = "record", feature = "check"))]
mod graph_record;
mod groups;
#[cfg(all(feature = "check", feature = "sub"))]
pub mod hilite;
#[cfg(feature = "check")]
mod inchi;
#[cfg(feature = "check")]
mod inchi_layers;
pub mod labels;
pub mod link;
pub mod logp_pred;
pub mod loss_report;
pub mod mech;
#[cfg(feature = "sub")]
pub mod moiety;
mod molfile_read;
#[cfg(feature = "check")]
pub mod parent_card;
pub mod peak_atoms;
mod pieces;
pub mod positions;
#[cfg(feature = "check")]
pub mod proposal;
pub mod protomer;
mod rule_sites;
pub mod rules;
mod rules_site;
#[cfg(feature = "check")]
pub mod sdf;
#[cfg(feature = "sel")]
pub mod sel;
mod shuffle;
mod smiles;
#[cfg(feature = "check")]
pub mod structure_file;
pub mod structures;
#[cfg(feature = "sub")]
pub mod substructure;
#[cfg(feature = "record")]
mod tp_detail;
#[cfg(feature = "record")]
mod tp_explain;
#[cfg(feature = "record")]
mod tp_hypothesis;
#[cfg(feature = "record")]
mod tp_ion_evidence;
pub mod tp_loss;
#[cfg(feature = "record")]
mod tp_next;
#[cfg(feature = "record")]
pub mod tp_products;
#[cfg(feature = "record")]
pub mod tp_rank;
#[cfg(feature = "record")]
pub mod tp_row;
#[cfg(feature = "record")]
pub mod tp_structures;
#[cfg(feature = "record")]
mod tp_where;
