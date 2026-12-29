//! The `quant` commands of their own file: `quant carryover` (the carry-over in the blanks of a sequence), `quant peptides`, `quant dia`, `quant proteins`; `quant targets` and `quant union` sit in
//! `features.rs`, beside the feature commands they read.

#[path = "../quant_carryover_cmd.rs"]
pub(crate) mod quant_carryover_cmd;

#[path = "../quant_lipids_cmd.rs"]
mod quant_lipids_cmd;

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "quant ion-ratio",
        "mzlab-cli quant ion-ratio FILE... --standards NAMES [--targets LIST | --rt-tol MIN] [--json] [--out PATH]   Ion-ratio 2002/657",
        crate::quant_ion_ratio_cmd::run,
    )
    .exits(&[0, 2, 3, 4, 5, 6]),
    Entry::new(
        "quant lipids",
        "mzlab-cli quant lipids FILE... --standards FILE [--polarity P] [--json] [--out PATH]   lipids by class",
        quant_lipids_cmd::run,
    )
    .schema("lipid-amounts/1")
    .exits(&[0, 2, 3, 4, 6]),
    Entry::new(
        "quant semi",
        "mzlab-cli quant semi TABLE.mzfeat --standards FILE [--unit TEXT] [--dry-run] [--json] [--out PATH]   semi-quantitation",
        crate::quant_semi_cmd::run,
    )
    .exits(&[0, 2, 3, 4, 6]),
    Entry::new(
        "quant dia",
        "mzlab-cli quant dia FILE... (--library L | --fasta F) ...   DIA peptides",
        crate::plain::quant_dia_cmd::run,
    )
    .schema("peptide-dia/1")
    .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new(
        "quant peptides",
        "mzlab-cli quant peptides --targets LIST FILE... ...   SRM, PRM peptides",
        crate::plain::panel_cmd::run,
    )
    .schema("peptide-panel/1")
    .exits(&[0, 2, 4, 5, 6]),
    Entry::new(
        "quant proteins",
        "mzlab-cli quant proteins FILE... --fasta F ...   label-free proteins",
        crate::plain::protein_cmd::run,
    )
    .schema("protein-quant/1")
    .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new(
    "quant carryover",
    "mzlab-cli quant carryover CSV --samples FILE [--set N=V] [--dry-run] [--out PATH]   carry-over",
    quant_carryover_cmd::run,
)
.schema("carryover/1")
.exits(&[0, 2, 3, 4, 6])];
