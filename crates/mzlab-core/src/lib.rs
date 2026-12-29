//! mzLab core: pure Rust, readable from `Read` or `&[u8]`, no native dependencies in the WASM graph.

#![forbid(unsafe_code)]
// the unit tests compare against the standard sorts
#![cfg_attr(test, allow(clippy::disallowed_methods))]
pub mod acquisition;
pub mod activations;
pub mod actor;
pub mod adduct_table;
#[cfg(feature = "agilent-d")]
pub mod agilent;
#[cfg(not(feature = "agilent-d"))]
#[path = "agilent/method_only.rs"]
pub mod agilent;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod analog;
pub mod analysis;
pub mod area_unit;
pub mod axisroutes;
pub mod baseline;
pub mod bench_stats;
pub mod blank_ratio;
pub mod blocks;
pub mod budget;
pub mod budget_auto;
pub mod calib;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod ccs;
pub mod centroids;
mod cespread;
pub mod chrom_background;
#[cfg(test)]
mod chrom_background_test;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod chromeleon;
pub mod chromlist;
pub mod cite;
pub mod coalesce;
pub mod composition;
pub mod compound_name;
pub mod comprep;
pub mod comproute;
pub mod conv;
pub mod csv_out;
pub mod csv_safe;
pub mod dad_delay;
pub mod ddafinestra;
pub mod difference;
pub mod diffroute;
pub mod early_scan;
pub mod ei;
pub mod elements;
pub mod entropy;
pub mod error;
pub mod figure_scene;
pub mod figure_svg;
pub mod figure_tiff;
pub mod filemethod;
pub mod fileroutes;
pub mod flexname;
pub mod formula_any;
pub mod functions;
pub mod gradient;
pub mod gunzip;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod hashio;
pub mod hrpeaks;
pub mod hrroutes;
pub mod hrscanbin;
pub mod hrscans;
pub mod hrstep;
pub mod idx_newer;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod idxcache;
mod idxcheck;
pub mod idxcycle;
pub mod idxread;
mod idxrows;
mod idxsample;
mod idxscan;
pub mod idxsearch;
mod idxshared;
pub mod idxsource;
pub mod idxwalk;
pub mod infusion;
pub mod intwin;
pub mod ion_image;
pub mod ion_judge;
pub mod ionfacts;
pub mod ionfill;
pub mod ionpattern;
pub mod ionscale;
pub mod ionstat;
pub mod ionstat_ions;
pub mod isofine;
pub mod isofit;
pub mod isofit_batch;
pub mod isofit_csv;
pub mod isofit_json;
pub mod isofit_peaks;
pub mod isofit_svg;
pub mod isofit_table;
pub mod isofit_xlsx;
pub mod isogroup;
pub mod isolated_ion;
pub mod isoscore;
#[cfg(feature = "isotopi-tutti")]
pub mod isotable;
pub mod iteminfo;
pub mod itemroutes;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod json;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod json_members;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod jsonb;
pub mod kinetics;
pub mod labmethods;
pub mod layout;
pub mod lock_mass;
pub mod lockmass;
pub mod lr;
pub mod manint;
pub mod manint_rtref;
mod mapaxis;
pub mod mapcascade;
pub mod mapcells;
pub mod mapgrid;
pub mod maproute;
pub mod mapscan;
pub mod mapscan_read;
mod mapsteps;
pub mod maptiles;
mod maptop;
pub mod mapzoom;
pub mod massdiff;
pub mod method;
pub mod method_fields;
pub mod method_fit;
pub mod method_mzml;
pub mod method_origin;
#[cfg(feature = "thermo")]
pub mod method_raw;
pub mod method_wiff;
pub mod methodcheck;
pub mod methodinfo;
pub mod methodjson;
pub mod methodview;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
mod mobility_axis;
#[cfg(feature = "mobility")]
#[warn(clippy::unwrap_used, clippy::indexing_slicing)]
pub mod mobility_frames;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod mobility_map;
pub mod ms2sim;
pub mod msngraph;
pub mod msnroute;
pub mod msntree;
pub mod msntree_build;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod mzidx;
mod mzidx_order;
pub mod mzidx_par;
pub mod mzidx_reader;
pub mod mzidx_spill;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod mzml;
#[cfg(feature = "mappa-dad")]
mod mzml_dad;
pub mod mzml_estimate;
#[cfg(any(not(target_family = "wasm"), feature = "valida"))]
pub mod mzml_validate;
mod mzmlarray;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod mzmlhead;
pub mod mzmlsrm;
pub mod mzmlwrite;
pub mod namemz;
pub mod nominal;
pub mod nominalbin;
pub mod nuclides;
pub mod numarray;
pub mod numfmt;
pub mod numpress;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod ole;
pub mod origin;
pub mod originroute;
pub mod pace;
pub mod pairing;
pub mod parentms2;
pub mod parentms2_set;
#[cfg(feature = "mappa-dad")]
pub mod pdapeaks;
pub mod peak1d;
pub mod peakq;
pub mod peakq_auto;
pub mod peakq_auto_click;
#[cfg(test)]
mod peakq_auto_test;
pub mod peakq_click;
pub mod peakq_lr;
pub mod peakq_lrauto;
#[cfg(test)]
mod peakq_reach_test;
pub mod pepsearch;
pub mod peptide;
pub mod peptide_panel;
pub mod periodic;
pub mod proteins;
pub mod provenance;
pub mod quant_ions;
pub mod rawcomp;
pub mod rawcomp_found;
pub mod rawcomp_json;
pub mod rawinfo;
pub mod rawiso;
mod rawiso_fig;
mod rawiso_fig_draw;
mod rawiso_found;
mod rawiso_json;
pub mod rawloss;
pub mod rawms2;
pub mod rawms2_checks;
pub mod rawms2_find;
mod rawms2_spec;
mod rawms2_where;
pub mod rawprofile;
pub mod rawprofile_fig;
pub mod rawscan;
mod rawscan_json;
pub mod rawxic;
mod rawxic_json;
mod rawxic_judge;
pub mod rawxic_mdf;
pub mod rawxic_trace;
mod readat;
pub mod readat_stream;
pub mod readers;
pub mod readers_centroids;
pub mod readers_finite;
pub mod readers_mzml;
pub mod readers_session;
pub mod readerxic;
#[cfg(not(target_arch = "wasm32"))]
pub mod readerxic_par;
pub mod runfolder;
pub mod runname;
pub mod samevalley;
pub mod score_terms;
pub mod shape_gates;
/// The points of a stored profile that are signal or beside it.
pub mod signal_runs;
mod specpeak;
#[cfg(test)]
mod specpeak_hr_tests;
#[cfg(test)]
mod specpeak_noise_tests;
#[cfg(test)]
mod specpeak_tests;
mod specsum;
#[cfg(test)]
mod specsum_tests;
pub mod spectrum_type;
pub mod spillrule;
#[cfg(all(test, feature = "statcmp"))]
mod statcmp_detected_test;
#[cfg(all(test, feature = "statcmp"))]
mod statcmp_test;
pub mod target_traces;
mod tic_ion;
pub mod ticbg;
mod ticbg_base;
pub mod ticbg_route;
pub mod ticbg_synth;
#[cfg(test)]
mod ticbg_test;
pub mod trace_fondo;
pub mod trace_fondo_arpls;
pub mod trace_fondo_poly;
pub mod trace_fondo_spec;
pub mod transport;
#[cfg(feature = "dad-analisi")]
pub mod uvfeat;
pub mod valley;
pub mod value_word;
pub mod version_guess;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod wiff;
pub use mzlab_picchi::peaks;
pub mod peak_labels;
pub mod peakext;
pub use mzlab_picchi::signal;
pub use mzlab_picchi::sortc;
pub mod bp4nta;
pub mod channels;
pub mod channels_uv;
pub mod cmdfuzzy;
pub mod design;
pub mod estimate;
pub mod estimates;
pub mod estimates_blank;
pub mod flow;
pub mod glob;
#[cfg(feature = "ms2annot")]
pub mod glycan;
pub mod jsonround;
pub mod kendrick;
mod linejoin;
#[cfg(feature = "thermo")]
pub mod methreader;
pub mod molecules;
pub mod mrmroutes;
pub mod mzcal;
mod mzcal_polar;
mod mzcal_routes;
pub mod mzrun;
pub mod pack;
pub mod pack_read;
#[cfg(test)]
mod pack_tests;
pub mod pca;
pub mod polturn;
pub mod pressure_unit;
pub mod profspec;
pub mod project;
pub mod publink;
pub mod pysum;
pub mod qaqc;
pub mod ratio;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
// raw.rs belongs to the formats work: its one std sort stays until that lands (then sortc::slice_ord)
#[allow(clippy::disallowed_methods)]
#[cfg(feature = "thermo")]
pub mod raw;
#[cfg(feature = "thermo")]
pub mod rawfilter;
#[cfg(feature = "thermo")]
pub mod rawreader;
#[cfg(feature = "thermo")]
mod rawreader_reactions;
pub mod reflist;
pub mod rng;
pub mod rois;
pub mod roles;
pub mod routes;
pub mod routes_held;
pub mod routes_open;
pub mod routes_sweep;
pub mod routes_xicbin;
pub mod rtref;
pub mod samples;
mod scan_window;
pub mod scaninfo;
pub mod scanname;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod scanparams;
pub mod scanpick;
pub(crate) mod scanrow;
pub mod scanstats;
pub mod scantable;
pub mod scanturn;
pub mod search;
pub mod search_box;
pub mod sequence;
pub mod series_union;
pub mod similarity;
pub mod smallint;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod sniff;
pub mod source;
pub mod spare;
pub mod specdeconv;
pub mod specdiff;
pub mod spechead;
pub mod specpeaks;
pub mod specres;
pub mod spectrum;
pub mod specwrite;
pub mod srm;
#[cfg(feature = "statcmp")]
pub mod statcmp;
#[cfg(feature = "statcmp")]
mod statcmp_plan;
pub mod statistics;
pub mod statmat;
pub mod statref;
pub mod statroute;
pub mod stats;
pub mod step;
pub mod subformulas;
pub mod subxic;
pub mod textread;
pub mod tracestat;
pub mod upload;
pub mod viewlayout;
pub mod window;
pub mod xlsx;
#[warn(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
pub mod xmltree;
pub mod zip;
pub mod zipread;
pub mod zipstream;

pub use error::{Error, Result};

/// Version of the core crate.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_set() {
        assert!(!version().is_empty());
    }
}
