//! Feature detection of mzLab: ion traces of the MS1 peaks of one file, in slabs of m/z read from the `.mzidx`.
//! `trace::detect` is the detection of mzFinder; `table::FileFeatures` is its result.
//! `family::build_families` joins isotopologues, adducts and in-source fragments of the same ion into families.
//! `pipeline::analyse` adds the quality of every peak (`quality`), the isotopologues (`isotopes`) and the MS2 with purity (`ms2`).

#![forbid(unsafe_code)]
pub mod adap_peak;
pub mod adducts;
pub mod align;
mod align_join;
pub mod align_mzmine;
mod aligned;
mod aligned_members;
mod aligned_meta;
mod aligned_ops;
mod aligned_perm;
#[cfg(feature = "attributio")]
pub mod attributio;
pub mod attrib;
pub mod axis;
pub mod background;
pub mod blank_fold;
pub mod blank_subtract;
pub mod broad;
pub mod broad_blank;
mod broad_front;
pub mod broad_gt;
pub mod card;
pub mod centwave;
mod channels;
#[cfg(feature = "chem")]
pub mod chem;
pub mod classes;
pub mod companions;
#[cfg(any(feature = "legacy", feature = "interp"))]
pub mod contaminant;
pub mod detect_route;
pub mod dia;
pub mod drift;
pub mod estimate_opt;
pub mod evid;
pub mod export;
#[cfg(any(feature = "legacy", feature = "interp"))]
pub mod export_inclusion;
#[cfg(feature = "interp")]
pub mod export_inclusion_tp;
pub mod export_ms;
pub mod export_mztab;
pub mod export_mztab_evidence;
pub mod export_write;
pub mod facts;
pub mod famalign;
pub mod family;
pub mod famrecord;
mod grouped_ions;
pub mod filters;
pub mod filters_blank;
pub mod filters_nts;
#[cfg(any(feature = "legacy", feature = "interp"))]
pub mod finder_base;
pub mod flow_compare;
pub mod flow_reports;
pub mod presence_noise;
pub mod flow_drift;
pub mod flow_export_annot;
pub mod flow_fbmn;
pub mod flow_semi;
pub mod flow_results;
pub mod flow_sweep;
mod flow_results_docs;
#[cfg(feature = "untargeted")]
pub mod flow_formula_ms1;
#[cfg(feature = "flow_formula")]
pub mod flow_formula_ms2;
#[cfg(feature = "flow_formula")]
pub mod flow_insilico;
pub mod flow_kinetic_class;
pub mod flow_conditions;
pub mod flow_trend;
mod flow_kinetic_class_cells;
mod flow_phase_cols;
pub mod flow_kinetic_cols;
pub mod flow_level;
pub mod flow_ms2;
pub mod flow_ms2_index;
#[cfg(feature = "untargeted")]
pub mod flow_pfas;
#[cfg(feature = "untargeted")]
mod flow_pfas_chlorine;
#[cfg(feature = "untargeted")]
mod flow_pfas_scans;
pub mod flow_pillars;
mod flow_pillars_judge;
pub mod flow_scheme;
pub mod tp_chains;
mod flow_scheme_react;
mod flow_scheme_svg;
mod flow_scheme_tree;
#[cfg(feature = "attributio")]
pub mod flow_regulatory;
#[cfg(all(feature = "attributio", any(feature = "record", feature = "crippen")))]
pub mod flow_rtpredict;
pub mod flow_screen_suspects;
mod flow_src;
pub mod flow_stat;
pub mod flow_suspects;
pub mod gapfill;
pub mod groups;
pub mod halogen;
mod histbin;
pub mod hypo;
pub mod iimn;
pub mod import;
pub mod inclusion_row;
// Parent/product MS2 comparability: the product structures (`record`) and the row interpretation (`interp`) both read it.
#[cfg(any(feature = "interp", feature = "record"))]
#[path = "interp/comparability.rs"]
pub mod comparability;
#[cfg(feature = "interp")]
pub mod interp;
pub mod interp_read;
pub mod ionnet;
pub mod isotopes;
pub mod kin_block;
pub mod lcenv;
pub mod kin_decay;
pub mod kinetic;
pub mod known;
#[cfg(feature = "legacy")]
pub mod legacy;
pub mod lists;
mod evidence;
mod lrnoise;
pub mod lrscreen;
mod lrscreen_dedup;
pub mod lrscreen_offset;
pub mod lrscreen_recenter;
pub mod massacc;
pub mod methods;
pub mod mrm;
pub mod ms2links;
pub mod ms2;
mod ms2isomer;
mod ms2own;
pub mod ms2spec;
mod mzscatter;
pub mod mztol;
#[cfg(feature = "figura")]
pub mod msnfigure;
pub mod nature;
pub mod netarcs;
#[cfg(any(feature = "legacy", feature = "interp"))]
pub mod network;
pub mod product_names;
pub mod nominal_hint;
pub mod nearest;
pub mod norm;
pub mod norm_propose;
#[cfg(feature = "attributio")]
pub mod normative;
pub mod pair;
pub mod params;
pub mod params_bands;
pub mod params_drift;
pub mod params_height;
pub mod params_unit;
pub(crate) mod peak_base;
#[cfg(feature = "chem")]
pub mod parent;
pub mod parent_formula;
pub mod parent_ions;
#[cfg(feature = "untargeted")]
pub mod pfas;
pub mod pipeline;
mod pipeline_steps;
pub mod polarity_pair;
#[cfg(any(feature = "legacy", feature = "interp"))]
pub mod polpair;
mod post;
pub mod prof;
mod prog;
pub mod qc;
pub mod qc_rsd;
pub mod quality;
pub mod quant_targets;
pub mod recipe;
pub mod recipe_lr;
pub mod regulatory;
pub mod report;
pub mod resolve;
pub mod row;
pub mod row_mobility;
pub mod row_split;
pub mod rowident;
pub mod rowlook;
pub mod rowmeta;
pub mod rowset;
pub mod rtfar;
pub mod rtmap;
pub mod rtref_align;
pub mod rtwarp;
pub mod runorder;
pub mod samples;
pub mod series;
pub mod series_parent;
mod slab_cuts;
mod slab_route;
pub mod signals;
pub mod slabs;
pub mod kin_series;
pub mod slots;
pub mod slots_link;
pub mod slots_semi;
pub mod uvquery;
pub mod spill;
/// The evidence words of a cell (detected, forced, filled, absent), shared by every output that reports a value per file.
pub use aligned_members::AddedRow;
pub use aligned::{evidence_word, EVIDENCE};
pub mod row_evidence;
pub use mzlab_core::sortc;
pub use recipe_lr::NOMINAL_GRID_TOUCH;
mod chunked;
pub mod plausible;
pub mod covariate;
pub mod flow_covariate;
pub mod flow_removal;
pub mod stat;
pub mod study;
pub mod steps;
pub mod store;
mod store_base;
mod store_read;
pub mod suspects;
pub mod suspects_listings;
mod sweep;
mod topmark;
pub mod tabcheck;
pub mod tags;
pub mod table;
pub mod tables;
pub mod tablediff;
pub mod target;
pub mod tp;
mod tp_block;
pub mod trace;
mod trace_base;
pub mod trace_estimate;
mod trace_params;
mod trace_text;
mod transf_base;
pub mod transitions;
pub mod union;
#[cfg(feature = "untargeted")]
pub mod untargeted;
pub mod uv_bands;
pub mod uv_text;
pub mod value_state;
pub mod view;
pub mod view_table;
pub mod weakfile;
pub mod why;

/// Version of the feature table and of the rules that produce it (changes when the output of `detect` changes).
pub const FEAT_VERSION: u32 = 3;

/// Version of this crate (the one the gate of quality `cancello.json` names): it changes when the output of the pipeline may change.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
