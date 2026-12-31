//! mzLab desktop: the native engine behind the `mzlab://` protocol of the window (`main.rs`, feature `app`).
//! Files are memory-mapped from the disk (`memmap2` lives only in this crate, never in the WASM graph); the answers are binary
//! (little-endian `f64` arrays with the layout of `mzlab-wasm`, no JSON) except errors and file summaries.

pub mod assoc;
pub mod assoc_linux;
#[cfg(target_os = "macos")]
mod assoc_mac;
pub mod assoc_os;
#[cfg(windows)]
mod assoc_win;
pub mod awake;
pub mod busy;
pub mod cli_mode;
mod conv_ensure;
mod conv_queue;
#[cfg(test)]
mod conv_queue_tests;
mod conv_run;
pub mod conv_save;
mod conv_stamp;
pub mod crash_note;
#[cfg(feature = "app")]
pub mod dialog;
pub mod download;
pub mod download_sources;
pub mod dropped;
mod early;
pub mod job_signal;
#[cfg(test)]
mod job_signal_tests;
pub use early::test_index_pause;
pub mod engine;
mod engine_cache;
pub mod export_saved;
mod feat;
mod feat_attributio;
mod feat_background;
mod feat_estimate;
mod feat_export;
mod feat_finder;
mod feat_fukui_sites;
mod feat_graph;
mod feat_held;
mod feat_import;
mod feat_progress;
mod feat_row;
mod feat_untargeted;
mod flow_batch;
mod flow_live;
mod flow_methods;
mod flow_progress;
mod flow_reuse;
mod flow_run;
mod flow_runs;
mod flow_stage;
mod flow_tables;
pub mod folder;
mod folder_facts;
mod heap_rest;
mod idx_progress;
pub mod idxbuild;
mod idxbuild_nat;
mod in_order;
pub mod insilico;
pub mod kept;
mod kept_nat;
pub mod libraries;
pub mod lights;
pub mod links;
mod llm;
pub mod mapped;
#[cfg(unix)]
mod mapped_guard;
mod mapped_volume;
pub mod menu_table;
pub mod msstore;
mod nat_xic;
mod natives;
mod natives_slots;
#[cfg(test)]
mod natives_tests;
pub mod normative;
pub mod opening;
pub mod panic_exit;
pub mod path_text;
pub mod portable;
pub mod protocol;
mod ram;
mod read_ahead;
pub mod recent;
#[cfg(test)]
mod recent_tests;
pub mod release;
pub mod rpc;
mod rpc_functions;
#[cfg(test)]
mod rpc_idx_tests;
mod rpc_lr;
mod rpc_masscal;
mod rpc_metodo;
mod rpc_msn;
mod rpc_mzpeak;
mod rpc_nat;
mod rpc_peaks;
mod rpc_pepdia;
mod rpc_pepsearch;
mod rpc_pfas;
mod rpc_proteins;
mod rpc_sequence;
mod rpc_source;
mod rpc_upload;
mod rpc_warm;
pub mod selfupdate;
pub mod selfupdate_admin;
pub mod selfupdate_pending;
pub mod selfupdate_place;
pub mod session_last;
#[cfg(test)]
mod session_last_tests;
pub mod session_work;
mod shape;
pub mod store;
pub mod sys_command;
mod temp_mzml;
pub mod update;
pub mod view_lost;
pub mod web_file;
pub mod wiff2;
pub mod window_look;
pub mod window_state;
mod zip_back;
mod zip_pick;
mod zlib_six;
pub mod zoom_level;

pub use engine::State;
pub use protocol::{handle, handle_body, Response};
