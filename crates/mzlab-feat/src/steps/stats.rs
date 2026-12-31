//! Descriptors of the statistics steps over the feature table (`stat/`): `table.stats`, `table.pca`, `table.kmd`, `table.compare`. They run natively and in the `.wasm` `flowtab`,
//! never in the `.wasm` `table`. Their defaults are those of `StatsOpts`, `PcaOpts` and `KmdOpts` (checked by `tests/stat.rs`).

use crate::plausible::Limits;
use mzlab_core::kendrick::{common_ids, ALL, MAX_CHARGE};
use mzlab_core::statcmp::fileresp::BAND;
use mzlab_core::statref::{RefOpts, FLOOR};
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

/// In the browser the `.wasm` `flowtab`, natively in `flow run` and the app.
pub(super) fn flowtab() -> RunsIn {
    RunsIn {
        wasm: Some("flowtab"),
        wasm_ceiling_bytes: Some(super::FEAT_CEILING),
        native: true,
    }
}

/// `table.stats`: Welch's t per comparison, one-way ANOVA, BH q-values and log2FC with a pseudocount (`stat::compare`).
pub(super) fn stats() -> Step {
    let params = vec![
        Param::number("pseudocount", "Pseudocount")
            .min(0.0)
            .unit("area")
            .doc("Added to every area before the logarithm and in the log2FC; without a value it is 3 x the median of the positive areas of the blanks, else of the reference, else the floor"),
        Param::number("floor", "Pseudocount floor")
            .min(0.0)
            .default_num(1000.0)
            .unit("area")
            .advanced()
            .doc("Smallest estimated pseudocount, and the one used when no file gives a noise level"),
        Param::text("states", "Accepted states")
            .advanced()
            .doc("Comma list of the cell states whose area counts, the others being missing; the default is every table state"),
        Param::choice("reinjections", "Re-injections", &["leave_out", "mean"])
            .default_str("leave_out")
            .advanced()
            .doc("A -R file is a second injection: leave_out drops it and warns, mean averages it with the first"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table"),
            Port::new("samples", DataType::Samples, "Roles of the files"),
            Port::new("design", DataType::Design, "Conditions, reference and comparisons"),
        ],
        outs: vec![Port::new("report", DataType::Report, "Tests per comparison, ANOVA and heat map data (stat/1)").format("stat/1")],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "error.stats.param", "error.stats.noReference", "error.stats.condition"],
        ..Step::core(
            "table.stats",
            "Compare conditions",
            "Welch's t on log2(area + pseudocount) for each comparison of the design and a one-way ANOVA over all the conditions, with Benjamini-Hochberg q-values and log2FC; refused with a reason and no number when a condition has fewer than 3 files. The p-values stay in this output: no view shows them.",
        )
    }
}

/// `table.pca`: the exploratory PCA of the table with the stability of the loadings (`stat::pca`).
pub(super) fn pca() -> Step {
    let params = vec![
        Param::number("factor", "Blank factor")
            .min(0.0)
            .default_num(3.0)
            .doc("A feature must exceed the blank level times this factor; skipped when no file is a blank"),
        Param::choice("stat", "Blank level", &["max", "mean"])
            .default_str("max")
            .doc("Level of the blank files: the maximum or the mean of their areas"),
        Param::integer("min_detect", "Files above the blank")
            .min(1.0)
            .default_num(1.0)
            .doc("Sample files that must exceed the blank threshold"),
        Param::number("min_intensity", "Minimum area")
            .min(0.0)
            .default_num(0.0)
            .unit("area")
            .doc("Smallest maximum area of a feature, and the area that counts as present"),
        Param::integer("min_samples", "Minimum samples present")
            .min(0.0)
            .default_num(2.0)
            .doc("Samples in which a feature must be present"),
        Param::choice("transform", "Transform", &["log", "none"])
            .default_str("log")
            .doc("log2 of the areas after the imputation, or the areas as they are"),
        Param::choice("scaling", "Scaling", &["pareto", "auto", "none"])
            .default_str("pareto")
            .doc("Pareto divides by the square root of the sd; auto divides by the sd and inflates the noise with few samples"),
        Param::integer("ncomp", "Components")
            .min(2.0)
            .max(20.0)
            .default_num(5.0)
            .doc("Components kept in scores and loadings"),
        Param::text("states", "Accepted states")
            .advanced()
            .doc("Comma list of the cell states whose area counts, the others being missing; below_loq is refused"),
        Param::choice("reinjections", "Re-injections", &["leave_out", "mean"])
            .default_str("leave_out")
            .advanced()
            .doc("A -R file is a second injection: leave_out drops it and warns, mean averages it with the first"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table"),
            Port::new("samples", DataType::Samples, "Roles of the files"),
        ],
        outs: vec![Port::new("report", DataType::Report, "Scores, loadings, explained variance, stability and ellipses")],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "error.stats.param", "err.stat.pca.few", "err.stat.pca.nofeatures", "err.stat.pca.param", "err.stat.blank.param"],
        ..Step::core(
            "table.pca",
            "Run PCA",
            "Principal components of the samples after the blank filter, the imputation and the scaling, with the variance explained and the stability of the loadings leaving one sample out; refused under 5 samples. A view: it tests nothing.",
        )
    }
}

/// `table.kmd`: the Kendrick mass defect and the candidate series of a repeating unit (`stat::analyse`).
pub(super) fn kmd() -> Step {
    let params = vec![
        Param::formula("unit", "Repeating unit", {
            let mut v = common_ids();
            v.push(ALL);
            v
        })
        .default_str("CF2")
        .doc("Unit of the Kendrick mass: a formula such as C2H4O, or all to try every common unit"),
        Param::number("tol_mda", "KMD window")
            .min(0.0)
            .default_num(3.0)
            .unit("mDa")
            .doc("Width of the KMD window of a series")
            .tip("Width of the KMD window; inside it a series keeps only ions that differ by whole units."),
        Param::integer("min_members", "Minimum members")
            .min(2.0)
            .default_num(3.0)
            .doc("Distinct nominal Kendrick masses a series needs"),
        Param::integer("charge", "Charge of the series")
            .min(1.0)
            .max(MAX_CHARGE)
            .doc("Charge of the ions of a series (default 1): at charge z they differ by the unit divided by z")
            .advanced(),
    ];
    Step {
        ins: vec![Port::new("table", DataType::Table, "Feature table")],
        outs: vec![Port::new("report", DataType::Report, "Kendrick values per ion and the candidate series").format("kmd/1")],
        params,
        runs_in: flowtab(),
        errors: vec!["err.stat.kmd.unit", "error.badStatInput"],
        ..Step::core(
            "table.kmd",
            "Kendrick mass defect",
            "KM and KMD of every ion and the series of ions that share the KMD, with their members, steps and retention trend.",
        )
    }
}

/// `table.compare`: every feature against the reference columns and the blank columns, to flag candidate transformation products (`statcmp::compare`).
/// No parameter has a default here: one that is not given takes the engine's default and says so in the `choices` of `compare/1`, as the CLI's does.
pub(super) fn compare() -> Step {
    let params = vec![
        Param::text("ref", "Reference columns")
            .doc("Comma list of case-insensitive globs over the file names (t0*), or role:reference, role:blank, time:0 when the samples file is wired"),
        Param::text("blank", "Blank columns")
            .doc("Globs or role:/time: selectors for the blank files; a column cannot also be a reference column"),
        Param::choice("quantity", "Quantity", &["area", "height"])
            .doc("area (default) or height; a CSV table carries areas only"),
        Param::number("factor", "Factor").min(0.0).doc("Ratio a feature must reach against the reference and the blank (default 3)"),
        Param::number("pseudocount", "Pseudocount")
            .min(0.0)
            .doc("Added to both sides of every ratio; default 3 x the median of the positive blank values"),
        Param::choice("pseudocount_rule", "Pseudocount rule", &["auto", "noise", "median"])
            .default_str("auto")
            .advanced()
            .doc("Auto judges presence by the noise of each row in the time-0 files when there is no blank"),
        Param::number("floor", "Pseudocount floor").min(0.0).advanced().doc("Smallest estimated pseudocount (default 1000)"),
        Param::number("rho_min", "Smallest rho").min(0.0).max(1.0).advanced().doc("Spearman rho over time that makes a rise or a fall (default 0.5)"),
        Param::number("response_band", "Response band").min(0.0).max(1.0).advanced().doc("A file under this response, or over its inverse, is named in warnings (default 0.5)"),
        Param::text("states", "Accepted states")
            .advanced()
            .doc("Comma list of the cell states whose area counts, the others being missing; below_loq is refused"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table"),
            Port { optional: true, ..Port::new("samples", DataType::Samples, "Roles and times of the files") },
            Port { optional: true, ..Port::new("index", DataType::Mzidx, "Scan index of the time-0 files (noise of each row)").many() },
        ],
        outs: vec![Port::new("report", DataType::Report, "Each feature against the reference and the blank (compare/1)")],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "err.compare.input", "err.compare.param", "err.compare.selector", "err.compare.overlap", "err.compare.duplicate", "err.compare.samples", "err.compare.quantity", "err.compare.noiseIndex", "err.stat.ref.notreated"],
        ..Step::core(
            "table.compare",
            "Compare with a reference",
            "Each feature against the reference (t0) and the blank columns: levels, ratios, log2 fold changes, shape over time and a class (candidate, blank_artefact, decreasing, unchanged, no_signal) that only sorts and filters; every row is kept.",
        )
    }
}

/// `table.kinetic_class`: one class per feature and condition (bell, rising, decreasing, background) with Max/T0, Max/blank, treated/dark, tmax and t1/2 (`flow_kinetic_class`).
/// The defaults are those of `table.compare` (`RefOpts::default()`, `FLOOR`); the file is opt-in, no existing output changes.
pub(super) fn kinetic_class() -> Step {
    let d = RefOpts::default();
    let params = vec![
        Param::choice("quantity", "Quantity", &["area", "height"]).default_str("area").doc("area or height; a CSV table carries areas only"),
        Param::number("factor", "Factor").min(0.0).default_num(d.factor).doc("Ratio a feature must reach against T0, the blank and the dark control"),
        Param::number("pseudocount", "Pseudocount").min(0.0).doc("Added to both sides of every ratio; default 3 x the median of the positive blank values"),
        Param::choice("pseudocount_rule", "Pseudocount rule", &["auto", "noise", "median"])
            .default_str("auto")
            .advanced()
            .doc("Auto judges presence by the noise of each row in the time-0 files when there is no blank"),
        Param::number("floor", "Pseudocount floor").min(0.0).default_num(FLOOR).advanced().doc("Smallest estimated pseudocount"),
        Param::number("drop", "Fall of a bell").min(0.0).max(1.0).default_num(d.drop).advanced().doc("A course that peaks inside the series and ends at or below this fraction of its peak is a bell"),
        Param::number("response_band", "Response band").min(0.0).max(1.0).default_num(BAND).advanced().doc("A file under this response, or over its inverse, is named in warnings"),
        Param::choice("columns", "Class columns", &["off", "on"]).default_str("off").doc("on also writes the table with class columns per condition (port features, .mzfeat only); off writes the report only"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port { optional: true, ..Port::new("samples", DataType::Samples, "Roles, times and series of the files") },
            Port { optional: true, ..Port::new("index", DataType::Mzidx, "Scan index of the T0 files (noise of each row)").many() },
        ],
        outs: vec![
            Port::new("report", DataType::Report, "One class per feature and condition (kinetic-class/1)").format("kinetic-class/1"),
            Port::new("features", DataType::Table, "The table with the class columns, same rows (only with columns on)").format("mzfeat"),
        ],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "err.compare.input", "err.compare.param", "err.compare.duplicate", "err.compare.quantity", "err.compare.noiseIndex", "err.kinclass.noTreated"],
        ..Step::core(
            "table.kinetic_class",
            "Kinetic class",
            "A class per feature and condition from its time course: bell (rise and fall), rising, decreasing or background, with Max/T0, Max/blank, treated/dark, tmax and t1/2; replicate means with their n; a class only sorts, every row is kept.",
        )
    }
}

/// `table.trend`: direction, size, monotonicity and a fit when the points allow it, with a priority from trend, intensity and level (`flow_trend`); every row is kept.
pub(super) fn trend() -> Step {
    use crate::flow_trend::{FULL_FOLD, MIN_FIT, MIN_FOLD, WEIGHTS};
    let params = vec![
        Param::choice("quantity", "Quantity", &["area", "height"]).default_str("area").doc("area or height; a CSV table carries areas only"),
        Param::number("min_fold", "Fold of a direction").min(1.0).default_num(MIN_FOLD).doc("Fold of the last point over the first that makes a row rising or falling"),
        Param::integer("min_fit", "Points for a fit").min(2.0).default_num(MIN_FIT).doc("Points a condition needs for the line of log2 area over time; with fewer the row says few_points"),
        Param::number("full_fold", "Fold of a full trend").min(1.0).default_num(FULL_FOLD).advanced().doc("Fold at which the size of a trend counts in full"),
        Param::number("w_trend", "Weight of the trend").min(0.0).default_num(WEIGHTS[0]).doc("Weight of the trend part in the priority"),
        Param::number("w_intensity", "Weight of the intensity").min(0.0).default_num(WEIGHTS[1]).doc("Weight of the intensity part in the priority"),
        Param::number("w_level", "Weight of the level").min(0.0).default_num(WEIGHTS[2]).doc("Weight of the identification level part (annot/1) in the priority"),
        Param::number("pseudocount", "Pseudocount").min(0.0).doc("Added to every mean before a ratio or a logarithm; default 3 x the median of the positive blank values"),
        Param::number("floor", "Pseudocount floor").min(0.0).default_num(FLOOR).advanced().doc("Smallest estimated pseudocount"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port { optional: true, ..Port::new("samples", DataType::Samples, "Roles, times and series of the files") },
            Port { optional: true, ..Port::new("levels", DataType::Annot, "Identification levels by row id (annot/1)") },
        ],
        outs: vec![Port::new("report", DataType::Report, "Trend and priority per feature, with the parts of the score (trend/1)").format("trend/1")],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "err.compare.input", "err.compare.param", "err.compare.duplicate", "err.compare.quantity", "err.trend.points"],
        ..Step::core(
            "table.trend",
            "Trend and priority",
            "How each feature changes across ordered samples: direction, size, monotonicity, a fit only with enough points, and a priority from trend, intensity and identification level with every part and weight printed; the number of points is on every row; it sorts, every row is kept.",
        )
    }
}

/// `table.covariate`: every feature against one variable of the samples file, each independent unit counted once (`flow_covariate`); every row is kept.
pub(super) fn covariate() -> Step {
    let params = vec![
        Param::text("variable", "Variable")
            .default_str("concentration")
            .doc("concentration, or a number column of the samples file"),
        Param::text("unit", "Independent unit")
            .default_str("reactor_id")
            .doc("Column that names the independent sample; its repeats and times count once"),
        Param::choice("methods", "Different methods", &["apart", "together"])
            .default_str("apart")
            .advanced()
            .doc("apart or together: whether files of different LC-MS methods are pooled; polarities never are"),
        Param::choice("quantity", "Quantity", &["area", "height"])
            .default_str("area")
            .advanced()
            .doc("area or height; a CSV table carries areas only"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port::new("samples", DataType::Samples, "Units, variable, roles and phases of the files"),
        ],
        outs: vec![
            Port::new("report", DataType::Report, "Points, rank correlation and adjusted p per feature, condition and phase (covariate/1)").format("covariate/1"),
            Port::new("sheet", DataType::Report, "The points as a sheet, one line per feature and unit").format("csv"),
        ],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "err.compare.input", "err.compare.param", "err.compare.duplicate", "err.compare.quantity"],
        ..Step::core(
            "table.covariate",
            "Compare with a variable",
            "How each feature goes with one variable of the experiments (pH, catalyst load): one point per independent unit, rank correlation per condition and phase with its interval and adjusted p; a variable that changes inside the units is read as a path per unit; polarities and methods stay apart; with too few units, a constant, mismatched sampling times or a variable that follows time a row is descriptive only; it says nothing about cause, every row is kept.",
        )
    }
}

/// `table.removal`: the removal of every feature between the confirmed phases of each reactor, from the areas (`flow_removal`).
pub(super) fn removal() -> Step {
    let params = vec![Param::choice("quantity", "Quantity", &["area", "height"])
        .default_str("area")
        .advanced()
        .doc("area or height; a CSV table carries areas only")];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port::new("samples", DataType::Samples, "Reactor, confirmed phase and times of the files"),
        ],
        outs: vec![
            Port::new("report", DataType::Report, "Apparent adsorption, light and total removal per feature and file (removal/1)").format("removal/1"),
            Port::new("sheet", DataType::Report, "The percentages as a sheet, one line per feature and file").format("csv"),
        ],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "err.compare.input", "err.compare.param", "err.compare.duplicate", "err.compare.quantity"],
        ..Step::core(
            "table.removal",
            "Removal by phase",
            "Apparent adsorption, light-phase and total removal of every feature in each reactor, from the measured areas against the baseline of that reactor; a change of signal and not a concentration; no ratio without a measured, unambiguous baseline and endpoint.",
        )
    }
}

/// `table.conditions`: in which conditions each feature is present, and whether their controls show it too (`flow_conditions`); no test, every row is kept.
pub(super) fn conditions() -> Step {
    let params = vec![
        Param::text("conditions", "Files of each condition").doc("NAME=file,file;NAME=file, controls included, * and ? allowed; empty: the series of the samples file"),
        Param::text("controls", "More controls").doc("Comma list of files that are controls whatever their role says; * and ? work"),
        Param::number("factor", "Ratio to the control").min(0.0).default_num(RefOpts::default().factor).doc("A condition passes with a mean area at least this many times the blank or the largest other control"),
        Param::number("min_share", "Share of the files").min(0.0).max(1.0).default_num(crate::flow_conditions::MIN_SHARE).advanced().doc("Share of the files of a condition that must have found the feature; a filled cell is not a find"),
        Param::choice("quantity", "Quantity", &["area", "height"]).default_str("area").advanced().doc("area or height; a CSV table carries areas only"),
        Param::boolean("proposed", "Proposed from the names").default_bool(false).advanced().doc("The report repeats it: the conditions come from the names of the files and nobody confirmed them"),
    ];
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp]),
            Port { optional: true, ..Port::new("samples", DataType::Samples, "Roles, times and series of the files") },
        ],
        outs: vec![
            Port::new("report", DataType::Report, "Presence of each feature in each condition (conditions/1)").format("conditions/1"),
            Port::new("sheet", DataType::Report, "The same as a sheet").format("csv"),
        ],
        params,
        runs_in: flowtab(),
        errors: vec!["error.badStatInput", "err.compare.input", "err.compare.param", "err.compare.selector", "err.compare.duplicate", "err.compare.quantity", "err.kinclass.noTreated"],
        ..Step::core(
            "table.conditions",
            "Present in conditions",
            "In which conditions each feature is present and whether the controls of that condition show it too: share of the files that found it, mean area and ratio to the blank or control; works without times and with one file per condition, makes no test, and every row is kept.",
        )
    }
}

/// `table.plausible`: the plausibility of the values the table shows (`plausible::to_json`); the defaults are those of `plausible::Limits`.
pub(super) fn plausible() -> Step {
    let d = Limits::default();
    let params = vec![
        Param::number("mz_min", "Lowest m/z").min(0.0).default_num(d.mz_min).unit("m/z").doc("A row below it is flagged: no LC-MS run reads there"),
        Param::number("mz_max", "Highest m/z").min(0.0).default_num(d.mz_max).unit("m/z").doc("A row above it is flagged"),
        Param::number("rt_max", "Longest run").min(0.0).default_num(d.rt_max).unit("min").doc("A row with an RT outside 0 and this value is flagged: check the unit of the times"),
        Param::number("width_max", "Widest peak").min(0.0).default_num(d.width_max).unit("min").advanced().doc("A detected peak wider than this, or with no width or apex, is flagged"),
        Param::number("ppm_max", "Largest ppm error").min(0.0).default_num(d.ppm_max).unit("ppm").doc("A row whose m/z is further than this from its neutral mass plus adduct is flagged; read only in a high-resolution table"),
        Param::number("mz_tol_da", "Alignment tolerance")
            .min(0.0)
            .unit("Da")
            .advanced()
            .doc("0.1 Da or more is unit resolution and the ppm error is not read; without a value the recipe stored in the table decides"),
    ];
    Step {
        ins: vec![Port::new("table", DataType::Table, "Feature table").accepts(&[DataType::Tp])],
        outs: vec![Port::new("report", DataType::Report, "Plausibility of the values (plausible/1)").format("plausible/1")],
        params,
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(super::FEAT_CEILING),
            native: true,
        },
        errors: vec!["error.badView"],
        ..Step::core(
            "table.plausible",
            "Value plausibility",
            "Seven checks of the numbers the table shows: finite values, m/z and RT inside a real run, no negative area or height, a width and an apex for every detected peak, rows with no peak in any file and the ppm error of the identity columns. Look at the values of a flagged row.",
        )
    }
}
