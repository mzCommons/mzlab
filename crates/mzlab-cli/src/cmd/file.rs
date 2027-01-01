//! The `file`, `raw`, `sample`, `trace`, `dad` and `spectrum` groups: what a file holds, how its samples are named and selected, its traces and spectra.

use super::{pre, Entry};
use crate::Outcome;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new("file list", "mzlab-cli file list DIR [--out PATH]   folder contents", |a| crate::folder_cmd::run(pre("list", a))).schema("folder/1"),
    Entry::new("file info", "mzlab-cli file info FILE... [--sample LIST] [--out PATH]   samples, channels", crate::file_info_cmd::run).schema("file_info/1").exits(&[0, 1, 2, 3, 4, 5]),
    Entry::new("file index", "mzlab-cli file index FILE... [--sample ID] [--out PATH] [--threads N]   build index cache", crate::file_index_cmd::run)
        .schema("index-build/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("file inventory", "mzlab-cli file inventory FILE.wiff... [--full]   WIFF contents", |a| crate::wiff_cmd::run(pre("list", a))),
    Entry::new("file verify", "mzlab-cli file verify OUT.wiff --against SRC.wiff...   equals sources?", |a| crate::wiff_cmd::run(pre("verify", a))),
    Entry::new("file items", "mzlab-cli file items FILE [--sample ID] [--no-points] [--out PATH]   page view", crate::items_cmd::run).schema("items/1").exits(&[0, 2, 4, 5, 6]),
    Entry::new("file method", "mzlab-cli file method FILE [--sample LIST] [--peaks] [--out PATH]   precursor, CE, DP, Q1", crate::method_cmd::run)
        .schema("file_method/1")
        .exits(&[0, 2, 4, 5, 6]),
    Entry::new("file sequence", "mzlab-cli file sequence FILE.sld [--out PATH]   Thermo sequence", crate::sequence_cmd::run)
        .schema("sequence/1")
        .exits(&[0, 2, 4, 6]),
    Entry::new("file functions", "mzlab-cli file functions FILE [--sample ID] [--out PATH]   lock mass or MS2", crate::functions_cmd::run)
        .schema("functions/1")
        .exits(&[0, 2, 4, 5, 6]),
    Entry::new("file channels", "mzlab-cli file channels FILE [--sample LIST] [--out PATH]   channels", crate::channels_cmd::run).schema("channels/1"),
    Entry::new("file pair", "mzlab-cli file pair FILE...   SCIEX companion", crate::pair_cmd::run).exits(&[0, 1, 2]),
    Entry::new("file validate", "mzlab-cli file validate FILE.mzML...   validity", validate).schema("mzml-validation/1").exits(&[0, 1, 2, 4]),
    Entry::new("file pack", "mzlab-cli file pack PATH... --out DIR [--part-size SIZE] [--name NAME] [--dry-run] [--force]   split into parts", pack_run).schema("pack-run/1").exits(&[0, 2, 3, 4, 6, 8]),
    Entry::new("file unpack", "mzlab-cli file unpack MANIFEST --out DIR [--parts DIR] [--dry-run] [--force]   rebuild files", unpack_run).schema("unpack-run/1").exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new("file check-pack", "mzlab-cli file check-pack MANIFEST [--parts DIR]   parts to resend", verify_run).schema("verify-pack/1").exits(&[0, 1, 2, 3, 4]),
    Entry::new("file convert", "mzlab-cli file convert INPUT... --out DIR [--name file|sample] [...]   files to mzML", crate::convert::run).schema("convert/1").exits(&[0, 1, 2, 3, 4, 5]),
    Entry::new("file mzpeak", "mzlab-cli file mzpeak INPUT... --out DIR [--force] [...]   files to mzPeak", mzpeak).schema("mzpeak-write/1").exits(&[0, 1, 2, 3, 4, 5, 6]),
    Entry::new("file mgf", "mzlab-cli file mgf INPUT... --out DIR [--force] [...]   MS/MS spectra to MGF", mgf).schema("mgf-write/1").exits(&[0, 1, 2, 3, 4, 5, 6]),
    Entry::new("file mzml", "mzlab-cli file mzml INPUT... --out DIR [--force] [...]   mzML again, new index", mzml).schema("mzml-write/1").exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new("raw info", "mzlab-cli raw info FILE... [--sample ID] [--probe N] [--offset-ion MZ[@RT]] [--tic] [--dry-run] [--out PATH]   data kind, grid", crate::raw_cmd::info_run)
        .schema("raw-info/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw cache", "mzlab-cli raw cache FILE... [--sample ID] [--check] [--out PATH]   index cache", crate::raw_cache_cmd::cache_run) .schema("raw-cache/1") .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw masscal", "mzlab-cli raw masscal FILE [--set N=V,...] [--sample ID] [--out PATH]   lock mass error", crate::raw_cmd::masscal::run) .schema("massacc/1") .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw log", "mzlab-cli raw log FILE --series ID [--out PATH]   .raw log series", crate::raw_cmd::log::run) .schema("raw-log/1") .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw events", "mzlab-cli raw events FILE [--sample ID] [--out PATH]   instrument events", crate::raw_cmd::events::run) .schema("raw-events/1"),
    Entry::new("raw xic", "mzlab-cli raw xic FILE... --mz LIST --rt A,B [--da D] [--ms-level N] [--polarity +|-] [--mz-offset OFF] [--set N=V,...] [--sample ID] [--limit N] [--dry-run] [--out PATH]   peak or trace", crate::raw_xic_cmd::xic_run)
        .schema("raw-xic/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw scan", "mzlab-cli raw scan FILE... --rt A,B ...   window spectrum", crate::raw_scan_cmd::scan_run)
        .schema("raw-scan/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw ms2", "mzlab-cli raw ms2 list|spectrum|xic|find|checks FILE [--precursor P] [--product LIST] [--loss LIST] [--formula LIST] [--rt A,B] [--tol DA] [--ppm P] [--ce E] [--top N] [--bin nominal|0.1] [--da D] [--set N=V,...] [--polarity +|-] [--sample ID] [--limit N] [--dry-run] [--out PATH]   MS2 by precursor", crate::raw_cmd::ms2::ms2_run) .schema("raw-ms2/1") .exits(&[0, 1, 2, 4, 5, 6]), Entry::new("raw where", "mzlab-cli raw where FILE... --mz X [--ppm N] [--tol DA] [--polarity +|-] [--sample ID] [--dry-run] [--out PATH]   where is this m/z", crate::raw_cmd::ms2::whr::where_run) .schema("raw-where/1") .exits(&[0, 1, 2, 4, 5, 6]), Entry::new("raw mdf", "mzlab-cli raw mdf FILE... --md LO-HI [--mz LO,HI] [--ms-level N] [--polarity +|-] [--sample ID] [--dry-run] [--out PATH]   mass-defect trace", crate::raw_cmd::ms2::mdf::mdf_run) .schema("raw-mdf/1") .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("sample vars", "mzlab-cli sample vars NAME...   names as variables", |a| crate::samples_cmd::run(pre("vars", a))),
    Entry::new("sample group", "mzlab-cli sample group NAME...   name groups", |a| crate::samples_cmd::run(pre("group", a))),
    Entry::new("sample table", "mzlab-cli sample table FILE... [--role R=W,..] [--text] [--out PATH]   name table", |a| crate::samples_cmd::run(pre("table", a))),
    Entry::new("sample roles", "mzlab-cli sample roles (NAME... | --names FILE|-) [--candidates]   roles from names", |a| crate::samples_cmd::run(pre("roles", a))), Entry::new("sample preview", "mzlab-cli sample preview (NAME... | --names FILE|-)   name fields", |a| crate::samples_cmd::run(pre("preview", a))),
    Entry::new("sample removal", "mzlab-cli sample removal INPUT.json [--json]   removal by reactor", |a| crate::samples_cmd::run(pre("removal", a))),
    Entry::new("sample import", "mzlab-cli sample import META.csv FILE|DIR... [--dry-run]   roles from CSV", |a| crate::samples_cmd::run(pre("import", a))).schema("sample-import/1").exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new("sample export", "mzlab-cli sample export S.json [--csv] [--out PATH]   metadata table", |a| crate::samples_cmd::run(pre("export", a))).exits(&[0, 2, 3, 4, 6])
        .examples(&["mzlab-cli sample export samples.json --out metadata.tsv"]),
    Entry::new("sample pair", "mzlab-cli sample pair S.json (FILE... | --table T.mzfeat) [--role R=W,..]   sample pairs, roles", |a| crate::samples_cmd::run(pre("pair", a))).schema("sample-pair/1").exits(&[0, 1, 2, 3, 4])
        .examples(&["mzlab-cli sample pair samples.json control.mzML sample.mzML --json"]),
    Entry::new("sample check", "mzlab-cli sample check S.json [FILE...]   design conflicts", |a| crate::samples_cmd::run(pre("check", a))).schema("sample-check/1").exits(&[0, 1, 2, 3, 4])
        .examples(&["mzlab-cli sample check samples.json control.mzML sample.mzML --json"]),
    Entry::new("sample list", "mzlab-cli sample list FILE...   samples of a file", |a| crate::samples_cmd::run(pre("list", a))).schema("sample-list/1").exits(&[0, 1, 2, 4, 8]),
    Entry::new("sample select", "mzlab-cli sample select FILE (--default | --sample LIST)   LIST picks", |a| crate::samples_cmd::run(pre("select", a))).schema("sample-select/1").exits(&[0, 2, 4, 5])
        .examples(&["mzlab-cli sample select run.wiff --default"]),
    Entry::new("sample design propose", "mzlab-cli sample design propose [FILE...] [--samples S.json] [--out PATH]   propose", |a| crate::design_cmd::run(pre("propose", a)))
        .schema("design_proposal/1")
        .exits(&[0, 2, 3, 4, 6]),
    Entry::new("sample design validate", "mzlab-cli sample design validate D.json [--samples S.json]   check", |a| crate::design_cmd::run(pre("validate", a)))
        .schema("design_check/1")
        .exits(&[0, 2, 3, 4]),
    Entry::new("sample design canonical", "mzlab-cli sample design canonical D.json [--out PATH]   canonical bytes", |a| crate::design_cmd::run(pre("canonical", a)))
        .schema("design_canonical/1")
        .exits(&[0, 2, 3, 4, 6]),
    Entry::new("trace chrom", "mzlab-cli trace chrom FILE --id ID [--sample ID] [--rt A,B] [--n N] [--format json|csv] [--out PATH]   channel trace", crate::trace_cmd::chrom)
        .schema("trace/1")
        .exits(&[0, 2, 4, 5, 6]),
    Entry::new("trace xic", "mzlab-cli trace xic FILE (--mz M[,M..] | --sweep LO:HI:STEP) [--ppm P | --da D | --tol T] [--smooth 3|5] [--rt A,B] [--n N] [--ms-level N] [--polarity +|-] [--sample ID] [--format json|csv] [--out PATH] [--ions] [--scan-type K] [--set N=V...] [--dry-run]   XICs", crate::trace_xic::xic)
        .schema("trace/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("trace background", "mzlab-cli trace background FILE [--sample ID] [--set N=V...]   background trace", crate::plain::background_cmd::run),
    Entry::new("trace mobility", "mzlab-cli trace mobility FILE ...   mobility map", crate::plain::mobility_cmd::run)
        .schema("mobility-map/1")
        .exits(&[0, 1, 2, 4, 5]),
    Entry::new("trace image", "mzlab-cli trace image FILE [--format json|csv|png] [--out PATH] ...   ion image", crate::plain::image_cmd::run)
        .schema("ion-image/1")
        .exits(&[0, 1, 2, 4, 5]),
    Entry::new("trace tic-ion", "mzlab-cli trace tic-ion FILE --rt MIN ...   ion of a TIC peak", crate::plain::tic_ion_cmd::run)
        .schema("tic-ion/1")
        .exits(&[0, 1, 2, 4, 5]),
    Entry::new("dad subtract", "mzlab-cli dad subtract FILE ...   DAD A minus B", |a| crate::dad_cmd::run(pre("subtract", a))),
    Entry::new("dad spectrum", "mzlab-cli dad spectrum FILE ...   UV spectrum", |a| crate::dad_cmd::run(pre("spectrum", a))),
    Entry::new("dad trace", "mzlab-cli dad trace FILE ...   UV trace", |a| crate::dad_cmd::run(pre("trace", a))),
    Entry::new("dad ms-at", "mzlab-cli dad ms-at FILE ...   MS at DAD time", |a| crate::dad_cmd::run(pre("ms-at", a))),
    Entry::new("dad delay", "mzlab-cli dad delay FILE ...   DAD-MS delay", |a| crate::dad_cmd::run(pre("delay", a))).schema("dad-delay/1"),
    Entry::new("dad peaks", "mzlab-cli dad peaks FILE ...   UV peaks", |a| crate::dad_cmd::run(pre("peaks", a))),
    Entry::new("dad purity", "mzlab-cli dad purity FILE --rt A,B ...   UV peak purity", |a| crate::dad_cmd::run(pre("purity", a))).schema("dad-purity/1"),
    Entry::new("spectrum get", "mzlab-cli spectrum get FILE (--rt MIN | --rt A,B | --scan NO) [--ms-level N] [--id CHANNEL] [--sample ID] [--sum] [--fill-ms T] [--minus FILE] [--minus-sample ID] [--minus-rt A,B] [--bin nominal|0.1 [--mz-offset OFF]] [--deconvolve] [--format json|csv] [--out PATH]   one spectrum", crate::spectrum_cmd::get)
        .schema("spectrum/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("spectrum compare", "mzlab-cli spectrum compare FILE [FILE_B] (--a-rt MIN|A,B | --a-scan NO) (--b-rt MIN|A,B | --b-scan NO) [--a-precursor MZ] [--b-precursor MZ] [--a-mz-offset OFF] [--b-mz-offset OFF] [--set tol=DA]   MS2 cosine", crate::spectrum_cmd::compare).schema("spectrum-compare/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("spectrum residual", "mzlab-cli spectrum residual FILE [FILE_B] (--a-rt MIN|A,B | --a-scan NO) (--b-rt MIN|A,B | --b-scan NO) [--a-precursor MZ] [--b-precursor MZ] [--set N=V]   MS2 minus reference", crate::spectrum_cmd::residual).schema("residual/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("lib default", "mzlab-cli lib default [FILE...] --catalog PATH|URL   default packages", crate::lib_default_cmd::run).schema("lib-default/1").exits(&[0, 2, 3, 4, 6]),
    Entry::new("lib edit", "mzlab-cli lib edit FILE.msp [--out PATH]   check, fix MSP", crate::lib_find_cmd::edit::run).schema("msp-edit/1").exits(&[0, 2, 4, 6]),
    Entry::new("lib find", "mzlab-cli lib find ...   library lookup", crate::lib_find_cmd::run).schema("lib-find/1"),
    Entry::new("lib import", "mzlab-cli lib import FILE... --dir OUTPUT_DIR   index mixed libraries", crate::lib_find_cmd::import::run).schema("lib-import/1").exits(&[0, 2, 4, 6]),
    Entry::new("lib manifest", "mzlab-cli lib manifest ...   library list", crate::lib_manifest_cmd::run).schema("lib-manifest/1"),
    Entry::new("lib sources", "mzlab-cli lib sources   public libraries", crate::lib_default_cmd::sources).schema("lib-sources/1").exits(&[0, 2]),
    Entry::new("spectrum match", "mzlab-cli spectrum match FILE (--rt MIN | --scan NO) --lib PATH... [--set tol=10,tol_unit=ppm,frag_da=0.01,top=15,analogs=false]   MS2 library match", crate::spectrum_cmd::match_run)
        .schema("libmatch/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("spectrum export", "mzlab-cli spectrum export FILE [--format mgf|msp|massbank|sirius]   export", crate::spectrum_cmd::export),
    Entry::new("spectrum list", "mzlab-cli spectrum list FILE [--ms-level N] [--id CHANNEL] [--node ID] [--precursor-tol T] [--merge-energies] [--sample ID] [--format json|csv] [--out PATH]   scan list", crate::spectrum_cmd::list)
        .schema("scanlist/1")
        .exits(&[0, 2, 4, 5, 6]),
    Entry::new("spectrum injections", "mzlab-cli spectrum injections FILE [--ms-level N] [--precursor MZ] [--sample ID] [--out PATH]   FIA injections", crate::spectrum_cmd::injections).schema("spectrum-injections/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("spectrum ions", "mzlab-cli spectrum ions FILE [--rt A,B | --injection N] [--ms-level N] [--precursor MZ] [--min-rel PCT] [--sample ID] [--format json|csv] [--out PATH]   mean ions", crate::spectrum_cmd::ions).schema("spectrum-ions/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("spectrum header", "mzlab-cli spectrum header FILE (--scan NO | --rt MIN) [--ms-level N] [--id CHANNEL] [--sample ID] [--resolutions] [--out PATH]   scan header", crate::spectrum_cmd::header).schema("scaninfo/1").exits(&[0, 2, 4, 5, 6]),
    Entry::new("spectrum dda-window", "mzlab-cli spectrum dda-window FILE --from MIN --to MIN   MS2 in a window", crate::plain::dda_window_cmd::run),
    Entry::new("spectrum link", "mzlab-cli spectrum link DECISIONS --row N --file F --precursor MZ [--unlink]   link MS2", crate::plain::ms2_link_cmd::run).schema("ms2links/1").exits(&[0, 2, 4, 6]),
];

// The commands that run nowhere in the wasm build are at the end of the file, so that the length of a function is not counted across the table above.
#[cfg(not(target_family = "wasm"))]
fn validate(a: Vec<String>) -> Outcome {
    crate::validate::run(a.into_iter())
}
// In the wasm build the command exists in the help but runs nowhere.
#[cfg(target_family = "wasm")]
fn validate(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file validate")
}

#[cfg(not(target_family = "wasm"))]
#[path = "../mzpeak_cmd.rs"]
mod mzpeak_cmd;
#[cfg(not(target_family = "wasm"))]
use mzpeak_cmd::{run as mzpeak, run_mgf as mgf, run_mzml as mzml};
#[cfg(target_family = "wasm")]
fn mzpeak(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file mzpeak")
}
#[cfg(target_family = "wasm")]
fn mgf(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file mgf")
}
#[cfg(target_family = "wasm")]
fn mzml(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file mzml")
}

#[cfg(not(target_family = "wasm"))]
use crate::pack_cmd::pack_run;
#[cfg(not(target_family = "wasm"))]
use crate::pack_read_cmd::{unpack_run, verify_run};
#[cfg(target_family = "wasm")]
fn pack_run(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file pack")
}
#[cfg(target_family = "wasm")]
fn unpack_run(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file unpack")
}
#[cfg(target_family = "wasm")]
fn verify_run(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file check-pack")
}
