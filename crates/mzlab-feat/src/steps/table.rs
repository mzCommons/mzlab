//! `features.align`, `features.gapfill`, `table.filter` and `export.table_csv`: the fields of `align::AlignParams`, `gapfill::FillParams`,
//! `filters::Rule`, `norm::Method` and the kinds of `export` that the table of the engine reads today.

use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

use super::{FEAT_CEILING, FEAT_WASM};

/// The steps that run in the `feat (detect)` module.
pub(super) fn feat_runs_in() -> RunsIn {
    RunsIn {
        wasm: Some(FEAT_WASM),
        wasm_ceiling_bytes: Some(FEAT_CEILING),
        native: true,
    }
}

/// The parameters of the family link of `famalign::link` (family mode only).
fn family_link_params() -> Vec<Param> {
    vec![
        Param::number("link_rt", "Family link RT")
            .min(0.0)
            .default_num(0.2)
            .unit("min")
            .doc("Family mode: largest RT distance between an ion and the root of its family in one file for the two rows to be joined")
            .advanced(),
        Param::number("max_span", "Family row span")
            .min(0.0)
            .default_num(0.5)
            .unit("min")
            .doc("Family mode: largest RT span of the groups joined in one row")
            .advanced(),
        Param::integer("min_dependent", "Family link files")
            .min(1.0)
            .default_num(1.0)
            .unit("files")
            .doc("Family mode: an ion that is mostly the base of its own family joins a family only if it follows its root in this many files")
            .advanced(),
    ]
}

/// `tol_da` of the steps that match m/z (`features.align`, `features.gapfill`, `features.ms2_link`): the tolerance on the unit axis, in Da.
pub(super) fn tol_da() -> Param {
    Param::number("tol_da", "m/z tolerance (Da)")
        .min(0.05)
        .max(1.0)
        .unit("Da")
        .doc("Unit axis only; left empty, the recipe of the file (measured window or 0.35 Da)")
        .estimate()
        .advanced()
}

/// Where `features.align` cuts a row of close isomers and joins the halves of a drifted one.
fn gap_params() -> [Param; 2] {
    [
        Param::number("split_gap", "Split gap")
            .min(0.0)
            .default_num(0.03)
            .unit("min")
            .doc("A row with two features of one file (close isomers) is cut at the RT gaps above this")
            .advanced(),
        Param::number("join_gap", "Join gap")
            .min(0.0)
            .default_num(0.3)
            .unit("min")
            .doc("Rows of one m/z that no file has both are joined when this close in RT: one compound whose RT drifted between files (0: never; high resolution only; never where a trace shows two apexes)")
            .tip("High resolution with gap filling: joins close rows of one m/z that share no file.")
            .advanced(),
    ]
}

/// `features.align`: joins the features of the files into the rows of the table (`famalign::align_families`, `align::align`).
pub(super) fn align() -> Step {
    let mut params = vec![
        Param::choice("mode", "Rows", &["family", "ion"])
            .default_str("family")
            .doc("One row per family of ions (isotopologues, adducts, in-source fragments) or one per ion"),
        Param::number("ppm", "m/z tolerance")
            .min(0.0)
            .default_num(5.0)
            .unit("ppm")
            .estimate()
            .doc("At unit resolution the engine reads a negative value as Da"),
        tol_da(),
        Param::number("rt_gap", "RT gap")
            .min(0.0)
            .default_num(0.1)
            .unit("min")
            .doc("Largest gap of RT between neighbouring features of one row"),
        Param::number("max_ppm_span", "Largest m/z span")
            .min(0.0)
            .default_num(10.0)
            .unit("ppm")
            .estimate()
            .advanced(),
        Param::boolean("drop_artefacts", "Drop artefacts")
            .default_bool(true)
            .advanced(),
        Param::boolean("cell_snr", "S/N per cell")
            .default_bool(false)
            .doc("Keep the S/N of the peak behind every detected cell: a .mzfeat column (format 3) and one datafile:F:snr column per file in the full CSV; empty where no peak was detected. Off: every byte stays")
            .tip("Keeps the S/N of each detected peak beside its area, in the table and the CSV.")
            .advanced(),
        Param::boolean("cell_window", "Integration window per cell")
            .default_bool(false)
            .doc("Keep the start of the window every detected cell was integrated over (with its width, the window): row/2 and row_traces/2 then give rt_lo and rt_hi per file. Off: every byte stays")
            .tip("Keeps the RT window each area was integrated over, to draw it on the chromatogram.")
            .advanced(),
    ];
    params.extend(gap_params());
    params.extend(super::table_algo::warp_params());
    params.push(
        Param::integer("weak_files", "Weak tier files")
            .min(0.0)
            .default_num(5.0)
            .unit("files")
            .doc("Features from 0.3 of the minimum height up are kept as rows only if this many files in a run show them; 0 = no weak tier")
            .advanced(),
    );
    params.push(
        Param::choice("recenter", "Recentre m/z", &["auto", "off"])
            .default_str("auto")
            .doc("Unit resolution only: subtracts from each file the m/z drift measured on the rows most files share (median of at least 5 anchors, applied from 0.05 Da), so a drifting file does not split a row")
            .tip("Unit resolution only: removes the m/z drift of each file, measured on shared rows, so rows stay whole.")
            .advanced(),
    );
    params.push(super::table_algo::mz_offset_param());
    params.push(super::table_algo::rt_ref_param());
    params.extend(family_link_params());
    Step {
        ins: vec![Port::new("peaks", DataType::Peaks, "Features of each file").many()],
        outs: vec![Port::new("table", DataType::Table, "Aligned feature table").lineage()],
        params,
        runs_in: feat_runs_in(),
        errors: vec!["error.memoryBudget", "error.newerFormat", "err.file.index", "error.badRecipe"],
        algorithms: super::table_algo::align(),
        default_algorithm: Some("groups"),
        presets: super::instrument_presets::tolerance(),
        ..Step::core(
            "features.align",
            "Align features",
            "Groups the features of all the files into rows by m/z and RT and writes the aligned table. Today one call (series::align_and_fill) does this and the filling of the gaps.",
        )
    }
}

/// `features.gapfill`: integrates the raw traces where a file has no feature (`gapfill`).
pub(super) fn gapfill() -> Step {
    let mut params = vec![
        Param::number("floor", "Noise floor")
            .min(0.0)
            .default_num(20_000.0)
            .unit("counts")
            .estimate(),
        Param::number("ppm", "m/z tolerance")
            .min(0.0)
            .default_num(5.0)
            .unit("ppm")
            .estimate()
            .doc("At unit resolution the engine reads a negative value as Da"),
        tol_da(),
        Param::number("rt_tol", "RT tolerance")
            .min(0.0)
            .default_num(0.1)
            .unit("min")
            .doc("Half width added to the window of RT"),
        Param::integer("min_points", "Minimum points")
            .min(2.0)
            .default_num(5.0)
            .advanced(),
        Param::integer("max_gap", "Maximum gap")
            .min(0.0)
            .default_num(2.0)
            .unit("scans")
            .doc("Scans a trace may miss between two of its points; 0 = consecutive scans")
            .advanced(),
        Param::integer("long_trace", "Long trace")
            .min(1.0)
            .default_num(400.0)
            .unit("scans")
            .doc("A trace longer than this is background and is not taken")
            .advanced(),
    ];
    params.extend(super::table_algo::dedup_params());
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table").lineage(),
            Port::new("index", DataType::Mzidx, "Scan index").many(),
        ],
        outs: vec![Port::new("table", DataType::Table, "Table with the gaps filled").lineage()],
        params,
        runs_in: feat_runs_in(),
        errors: vec!["error.memoryBudget", "err.file.index", "error.badRecipe"],
        algorithms: super::table_algo::gapfill(),
        default_algorithm: Some("integrate"),
        presets: super::instrument_presets::tolerance(),
        ..Step::core(
            "features.gapfill",
            "Fill gaps",
            "Where a file shows no feature of a row, integrates its raw trace in the window of the row and marks the cell as filled.",
        )
    }
}

/// `table.filter`: the rules of `filters::Rule` and the normalisation of `norm::Method` as a view over the table; the table is not changed.
pub(super) fn filter() -> Step {
    let mut params = vec![
        Param::integer("min_detected", "Minimum files")
            .min(0.0)
            .unit("files")
            .doc("Peaks found by the detection in at least this many files that are not blanks; left empty, the rule is off"),
        Param::number("min_replicate_fraction", "Minimum replicate fraction")
            .min(0.0)
            .max(1.0)
            .unit("fraction")
            .doc("A row is kept if, in at least one group of replicates (same series, role, time and concentration, or the same group when it is set), it is detected in at least this fraction of the files, rounded to a whole file and at least one; left empty, the rule is off")
            .tip("Kept if some replicate group has the row detected in at least this fraction of its files."),
        Param::number("min_area", "Minimum area")
            .min(0.0)
            .unit("counts")
            .doc("The largest area over the files is at least this; left empty, the rule is off"),
        Param::number("min_height", "Minimum height")
            .min(0.0)
            .unit("counts")
            .doc("The largest height over the files is at least this; left empty, the rule is off"),
    ];
    params.extend(blank_params());
    params.extend([
        Param::boolean("qc_zero", "Count missing QC as 0")
            .doc("The QC CV counts the QC files without a peak as 0 and the row needs no minimum of them; the series still needs the minimum number of qc files"),
        Param::number("qc_cv_max", "Maximum QC CV")
            .min(0.0)
            .unit("percent")
            .doc("CV of the areas over the files with the role qc is at most this; a row needs a peak in at least the minimum number of them; fewer qc files than that is the error error.qc.tooFew; left empty, the rule is off"),
        Param::integer("qc_min_files", "Minimum QC files")
            .min(2.0)
            .default_num(3.0)
            .unit("files")
            .doc("QC files with a peak that the row needs for the QC rule, and QC files that the series needs"),
    ]);
    params.extend(filter_tail_params());
    Step {
        version: 2,
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port::new("samples", DataType::Samples, "Roles and times of the files"),
        ],
        outs: vec![Port::new("table", DataType::Table, "Table view with the rows kept").lineage()],
        params,
        runs_in: RunsIn {
            wasm: Some("table"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["error.badView", "error.badSamples", "error.newerFormat", "error.qc.tooFew"],
        ..Step::core(
            "table.filter",
            "Filter table",
            "Keeps the rows that pass an ordered list of rules over the samples (samples/1); blanks and dark files never count as samples, and a rule that cannot be evaluated is an error.",
        )
    }
}

/// The blank rule of `table.filter`: the ratio and the options of what is compared with the blank.
fn blank_params() -> Vec<Param> {
    vec![
        Param::number("blank_ratio", "Sample to blank ratio")
            .min(0.0)
            .unit("fraction")
            .doc("The largest area of a sample is at least this many times the mean area of the blanks; needs a blank in the samples; left empty, the rule is off"),
        Param::choice("blank_quantity", "Blank quantity", &["area", "height", "norm_area"])
            .default_str("area")
            .doc("What is compared with the blank: area, height or normalised area; used with the sample to blank ratio only"),
        Param::choice("blank_stat", "Blank level", &["mean", "max"])
            .default_str("mean")
            .doc("The blank level of a row: mean or maximum over the blank files (a blank without a peak counts as 0)"),
        Param::choice("blank_scope", "Blank comparison", &["max_feature", "each_feature"])
            .default_str("max_feature")
            .doc("max_feature judges the row by its best sample; each_feature keeps it only if every sample with a peak reaches the threshold"),
        Param::choice("blank_cells", "Blank cells", &["detected", "all"])
            .default_str("detected")
            .doc("detected counts only the blank cells the detection found (a gap-filled or missing blank cell is 0, as in mzmine); all also counts the gap-filled blank cells, the behaviour of version 1")
            .tip("Which blank cells set the blank level: only the detected ones, or the gap-filled ones too."),
        Param::boolean("blank_subtract", "Subtract the blank")
            .doc("The view shows sample minus ratio times the blank level, not below 0, instead of only filtering, on the quantity chosen (areas, or heights when the quantity is height); each sample uses the blanks of its own batch or matrix with the matching below; the ratio is at least 1 when any blank option is set; the counts list the first 200 dropped rows with their fold (dropped_total, truncated) and the files that used all blanks"),
        Param::choice("blank_match", "Blank matching", &["all", "batch", "matrix"])
            .default_str("all")
            .doc("all compares every sample with all blanks; batch or matrix compares each sample only with the blanks of its batch or matrix (samples/1), and a sample with none falls back to all blanks, listed per file in the counts as blank_fallback")
            .tip("Compare each sample only with the blanks of its batch or matrix; others use all blanks."),
        Param::boolean("blank_keep_istd", "Keep the internal standard")
            .doc("The internal-standard row skips the blank rule, because it is spiked in the blanks too; needs the normalisation istd"),
    ]
}

/// The last parameters of `table.filter`: duplicates, MS2, normalisation and its internal standard.
fn filter_tail_params() -> Vec<Param> {
    vec![
        Param::number("dup_ppm", "Duplicate m/z window")
            .min(0.0)
            .unit("ppm")
            .doc("Of the rows within this many ppm in m/z and the duplicate RT window of each other only the one with the largest area is kept; left empty, the rule is off"),
        Param::number("dup_da", "Duplicate m/z window (Da)")
            .min(0.05)
            .max(1.0)
            .unit("Da")
            .doc("Unit axis only: of the rows within this many Da in m/z and the duplicate RT window of each other only the one with the largest area is kept; dup_ppm on a unit-resolution table is an error; left empty, the rule is off")
            .tip("Of rows this many Da apart in m/z and close in RT, only the strongest is kept."),
        Param::number("dup_rt", "Duplicate RT window")
            .min(0.0)
            .default_num(0.1)
            .unit("min")
            .doc("RT distance under which two rows may be duplicates; used with the duplicate m/z window only"),
        Param::choice("order", "Row order", &["table", "evidence"])
            .default_str("table")
            .doc("table keeps the order of the table; evidence puts the rows detected in two or more files first and the ones detected in one file at the end, the highest first in both; no row is removed, and a table of one file keeps its order")
            .tip("With evidence, the rows detected in one file go to the end and none is removed."),
        Param::boolean("require_ms2", "Require MS2").doc("An MS2 is linked to the peak; left empty, the rule is off"),
        Param::choice("normalize", "Normalisation", &["none", "sum", "median", "pqn", "istd", "istd_nearest", "istd_windows", "istd_propose"])
            .default_str("none")
            .doc("Scale of the areas of each file: total area or median area")
            .tip("Scale each file by its total area, its median area, its dilution (pqn) or the area of the internal standard."),
        Param::integer("istd_id", "Internal standard row").min(0.0).doc("Id of the row of the internal standard; used with the normalisation istd"),
        Param::number("istd_mz", "Internal standard m/z")
            .min(0.0)
            .doc("m/z of the internal standard, with its RT: the nearest row (5 ppm, 0.2 min) is the standard; used with the normalisation istd when no row id is set")
            .tip("m/z of the internal standard; with its RT, the nearest row is the standard."),
        Param::text("istd_ids", "Standard rows")
            .doc("Ids of the rows of the internal standards, comma separated; used with the normalisation istd_nearest: each row takes the factor of the standard nearest in RT")
            .tip("Row ids of the internal standards, comma separated; each row is scaled by the nearest in RT."),
        Param::text("istd_windows", "Standard windows")
            .doc("With the normalisation istd_windows: one entry per standard as row id, colon, RT window in min, comma separated, e.g. 1:0-5, 3:5-12; a row in no window takes the nearest standard in RT and is counted as outside")
            .tip("Standard and RT window, e.g. 1:0-5, 3:5-12."),
        Param::number("istd_min_rate", "Least detection rate")
            .min(0.0)
            .max(1.0)
            .default_num(0.9)
            .doc("With the normalisation istd_propose: the least share of the files that decide the scale with a peak of the row; the counts list the best 20 rows, nothing is scaled")
            .tip("Least share of the files with a peak for a row to be proposed as a standard."),
        Param::number("istd_rt", "Internal standard RT")
            .min(0.0)
            .unit("min")
            .doc("RT of the internal standard; used with its m/z"),
    ]
}

/// `table.drift`: the correction of the drift of the areas along the order of injection (`drift::correct`), a view over the table.
pub(super) fn drift() -> Step {
    let params = vec![
        Param::choice("method", "Curve", &["linear", "loess"])
            .default_str("linear")
            .doc("Line or local line (LOESS) through the areas of the QC files of each batch, against the position of the injection"),
        Param::number("span", "LOESS span")
            .min(0.1)
            .max(1.0)
            .default_num(0.75)
            .unit("fraction")
            .doc("Share of the QC files of a batch in the neighbourhood of each fit; used by the local line only"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table"),
            Port::new("samples", DataType::Samples, "Roles and injection order of the files"),
            Port::new("design", DataType::Design, "Batches of the files"),
        ],
        outs: vec![Port::new("table", DataType::Table, "Table view with a factor for every cell").lineage()],
        params,
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["error.badView", "error.drift.noOrder", "error.drift.tooFewQc", "error.drift.qcNotAtEnds"],
        ..Step::core(
            "table.drift",
            "Correct drift",
            "Brings the areas of each batch to the level of the QC files along the order of injection; refused with fewer than 5 QC files in a batch or QC files that are not at the start and the end of it. The measured areas are never overwritten.",
        )
    }
}

/// `export.table_csv`: the table file of `export::csv_full` and its siblings.
pub(super) fn export_csv() -> Step {
    let params = vec![Param::choice(
        "kind",
        "Format",
        &["full", "full_mzmine", "quant", "csv_semicolon"],
    )
    .default_str("full")
    .doc("full: one row per feature with the summaries; full_mzmine: the same with the words of mzmine for the filled and targeted cells; quant: the areas for FBMN; csv_semicolon: the sheet of features with ;"),
    Param::boolean("na_state", "NA apart from absent")
        .default_bool(false)
        .doc("full and full_mzmine: a cell the file did not measure is NA instead of UNKNOWN; off: the file is unchanged"),
    Param::boolean("blank_fold", "Blank fold column")
        .default_bool(false)
        .doc("full and full_mzmine: adds the column blank_fold, the fold of the first blank rule; off: unchanged"),
    Param::boolean("qc_rsd", "QC RSD columns")
        .default_bool(false)
        .doc("full and full_mzmine: adds qc_rsd_area, qc_rsd_height, qc_rsd_norm (with a normalisation) and qc_n over the qc files; off: unchanged")];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port::new("samples", DataType::Samples, "Roles and times of the files"),
        ],
        outs: vec![Port::new("report", DataType::Report, "Table as CSV").format("csv")],
        params,
        runs_in: RunsIn {
            wasm: Some("table"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["error.badView", "error.badSamples", "error.newerFormat"],
        ..Step::core(
            "export.table_csv",
            "Export CSV",
            "Writes the feature table, under the view of the filter step when one is wired, as a CSV file; the column names carry the file names, so equal names give equal bytes.",
        )
    }
}

/// `export.annotations`: one CSV with the candidates of every identification method of the plan beside each feature, with the level and the evidence (`flow_export_annot`).
pub(super) fn export_annotations() -> Step {
    let optional = |p: Port| Port {
        optional: true,
        ..p
    };
    let params = vec![
        Param::integer("top_per_method", "Candidates per method")
            .default_num(10.0)
            .min(1.0)
            .doc("The most candidates written for each feature and method, best first by the score of that method")
            .tip("Candidates kept per feature and method."),
        Param::text("min_level", "Lowest level")
            .doc("Only features whose annot.level decision is at this level or better are written, for example 3a (order 1, 2a, 2b, 3a, 3b, 4, 5, 0); left empty every feature is written")
            .tip("Write only features at this level or better; empty = all."),
        Param::choice("separator", "Separator", &["comma", "semicolon"])
            .default_str("comma")
            .doc("comma: the usual CSV; semicolon: for spreadsheets with a decimal comma"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table (.mzfeat)"),
            optional(Port::new("candidates", DataType::Candidates, "Library and in silico candidates (candidates/1)").many()),
            optional(Port::new("screen", DataType::Candidates, "Suspect candidates (screen/1 of screen.suspects)").many()),
            optional(Port::new("formulas", DataType::Formulas, "Candidate formulas (formula.ms1, formula.ms2)").many()),
            optional(Port::new("annot", DataType::Annot, "Level and evidence per feature (annot.level)")),
        ],
        outs: vec![Port::new("report", DataType::Report, "Annotations as CSV").format("csv:annotations")],
        params,
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["err.flow.annotations.level", "err.flow.annotations.manifest"],
        ..Step::core(
            "export.annotations",
            "Export annotations",
            "Writes one CSV with, for every feature, the candidates of every identification method of the plan side by side (standard, library, in silico, suspect, formula), each with its own score and name, and the level and reason annot.level gave. It adds no identity and raises no level.",
        )
    }
}

/// `export.mztab`: the table as mzTab-M 2.0 (`export_mztab`), a format that other programs read.
pub(super) fn export_mztab() -> Step {
    let optional = |p: Port| Port {
        optional: true,
        ..p
    };
    let params = vec![Param::boolean("cell_state", "State of each cell")
        .default_bool(false)
        .doc("Adds the optional columns opt_assay[n]_cell_state: the state word of every abundance cell (detected, forced, filled, absent, na); off: the file is unchanged")
        .tip("Adds a state word per abundance cell (optional columns).")];
    Step {
        params,
        ins: vec![
            Port::new("table", DataType::Table, "Feature table"),
            Port::new("samples", DataType::Samples, "Roles and times of the files"),
            optional(Port::new("annot", DataType::Annot, "Names and levels (annot/1 of annot.level) of the same table")),
            optional(Port::new("candidates", DataType::Candidates, "Library candidates (candidates/1 of table.match) of the same table: the evidence section").many()),
        ],
        outs: vec![Port::new("report", DataType::Report, "Table as mzTab-M").format("mztab")],
        runs_in: RunsIn {
            wasm: Some("table"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["error.badView", "error.badSamples", "error.newerFormat", "err.flow.export.evidence"],
        ..Step::core(
            "export.mztab",
            "Export mzTab-M",
            "Writes the feature table, under the view of the filter step when one is wired, as an mzTab-M 2.0 file: one small molecule and one feature per row, areas per file and per group. With the library candidates and the levels of the plan a row has the name and the level annot.level gave, and the evidence section has one row per library match with the file and the scan of its spectrum; a name without such a match is not written. Without them every row is reliability 4 (unknown compound). The export adds no identity and raises no level.",
        )
    }
}

/// `export.fbmn_bundle`: the three files GNPS feature-based molecular networking takes (`flow_fbmn`), exported with the steps of `mzlab-cli` like `export.annotations`.
pub(super) fn export_fbmn_bundle() -> Step {
    let optional = |p: Port| Port {
        optional: true,
        ..p
    };
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table (.mzfeat)"),
            Port::new("spectra", DataType::Spectra, "MS2 spectra of the features (MGF of spectra.ms2 made with the table)"),
            optional(Port::new("groups", DataType::Report, "Ion identity edges (ionnet/1 of features.group)")),
        ],
        outs: vec![
            Port::new("quant", DataType::Report, "Quantification table for GNPS (CSV)").format("csv:fbmn_quant"),
            Port::new("mgf", DataType::Spectra, "One MS2 spectrum per feature, SCANS = row ID (MGF)"),
            Port::new("pairs", DataType::Report, "Supplementary pairs of ion identity networking (CSV)").format("csv:fbmn_pairs"),
        ],
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["err.flow.fbmn.groups"],
        ..Step::core(
            "export.fbmn_bundle",
            "Export for GNPS (FBMN)",
            "Writes the files GNPS feature-based molecular networking takes: the quantification table (row ID, m/z, retention time, one peak area column per file, 0 where a file has no peak), the MS2 spectra as one MGF record per feature (the most intense scan; SCANS and FEATURE_ID are the row ID) and, when features.group ran, the supplementary pairs of ion identity networking. It adds no identity and removes no row. The spectra and the pairs must come from the same table as the table input: the files join on the row ID, and a filtered view renumbers the rows.",
        )
    }
}
