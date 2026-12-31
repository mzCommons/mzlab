//! `formula.ms1`, `formula.ms2` and `rt.predict`: the molecular formula from the MS1 and from the MS2 spectrum, and the plausibility of a retention time. The
//! parameters are the fields of `untargeted::formula_id::Opts`, of `ReviewSettings` (keys of `[review]` in `campaign.toml`) and of `RtModel::train`.

use mzlab_core::step::{
    Algorithm, Applicability, DataType, Param, Port, Reference, RunsIn, Status, Step,
};

use super::ident::{algorithm, attributio_step, hr, hr_ms2};

/// The `.wasm` `untargeted` that runs `formula_id`, and its fixed ceiling (`limit` of `tools/build_feat_wasm.sh`).
const UNTARGETED_WASM: &str = "untargeted";
const UNTARGETED_CEILING: u64 = 512_000;

/// The ions `mzlab_core::composition::compose` knows (`ADDUCT_ATOMS`).
const IONS: [&str; 13] = [
    "[M+H]+",
    "[M+NH4]+",
    "[M+Na]+",
    "[M+K]+",
    "[M-H]-",
    "[M+Cl]-",
    "[M+HCOO]-",
    "[M+CH3COO]-",
    "[M+H-H2O]+",
    "M+.",
    "M-.",
    "[M]+",
    "[M]-",
];

/// `formula.ms1`: candidate formulas from the exact mass and the isotope pattern of the MS1 at the apex (`untargeted::formula_id::identify`).
pub(super) fn ms1() -> Step {
    let params = vec![
        Param::choice("ion", "Ion", &IONS).default_str("[M+H]+"),
        Param::integer("z", "Charge")
            .min(1.0)
            .estimate()
            .doc("Absent: the isotope finder decides, and 1 when it finds no pattern; above 1 the formulas are those of the ion itself"),
        Param::number("tol_ppm", "m/z tolerance")
            .min(0.0)
            .default_num(5.0)
            .unit("ppm"),
        Param::text("elements", "Elements")
            .estimate()
            .doc("Ranges as C:0-50,H:0-100. Absent: C:0-50,H:0-100,N:0-8,O:0-15,P:0-2,S:0-3 plus the heavy elements the finder sees in the spectrum; the text given is searched as written"),
        Param::choice("nitrogen", "Nitrogen rule", &["none", "odd", "even"]).default_str("none"),
        Param::number("rdb_min", "Smallest RDB").default_num(0.0),
        Param::integer("max_results", "Formulas kept").min(1.0).default_num(10.0),
        Param::integer("max_charge", "Highest charge tried")
            .min(1.0)
            .default_num(3.0)
            .doc("Charges the isotope finder looks at")
            .advanced(),
        Param::boolean("require_c13", "Require 13C peak")
            .default_bool(true)
            .doc("The isotope finder accepts a pattern only with the 13C peak")
            .advanced(),
    ];
    Step {
        ins: vec![
            // the CSV of features.table; a .mzfeat stays accepted as the identify template wires it today
            Port::new("features", DataType::Table, "Aligned feature table")
                .accepts(&[DataType::Report])
                .formats(&["csv:table", "mzfeat"])
                .requires(hr()),
            Port::new("index", DataType::Mzidx, "Scan index (MS1 at the apex)")
                .many()
                .accepts(&[DataType::Mzml]),
        ],
        outs: vec![Port::new("formulas", DataType::Formulas, "Ranked formulas per feature")],
        params,
        runs_in: RunsIn {
            wasm: Some(UNTARGETED_WASM),
            wasm_ceiling_bytes: Some(UNTARGETED_CEILING),
            native: true,
        },
        algorithms: vec![compose_isotopes()],
        default_algorithm: Some("compose_isotopes"),
        errors: vec!["err.formulaId.param", "err.formulaId.finder", "err.comp.ion"],
        ..attributio_step(
            "formula.ms1",
            "Formula from MS1",
            "Candidate molecular formulas of each feature from the exact mass and, when the isotope finder finds a pattern, from the isotope pattern. The list is ordered by score and by a confidence that is a share of the list. You choose the formula.",
        )
    }
}

fn compose_isotopes() -> Algorithm {
    Algorithm {
        references: vec![Reference {
            doi: "10.1186/1471-2105-8-105",
            citation_key: "kind2007seven",
            note: "heuristic rules that filter molecular formulas of accurate mass (RDB, nitrogen rule, element ratios)",
        }],
        ..algorithm(
            "compose_isotopes",
            "Mass and isotope pattern",
            "Exact-mass search over the element ranges (compose in crates/mzlab-core/src/composition.rs), scored on the mass error and on the fit of the isotope pattern that the finder takes from the spectrum (untargeted/formula_id.rs). Without a pattern only the mass term counts.",
            Status::Available,
        )
    }
}

/// `formula.classes`: the formulas of `formula.ms1` grouped by element class, counted and summed per file. The limits are
/// those of `flow_formula_ms1::classes::Limits`.
pub(super) fn classes() -> Step {
    let ratio = |name, title, doc| {
        Param::number(name, title)
            .min(0.0)
            .default_num(0.0)
            .doc(doc)
    };
    let params = vec![
        Param::text("elements", "Element limits")
            .default_str("any")
            .doc("Ranges as C:0-40,H:0-80,O:0-20; an element not listed is outside. any: no element limit"),
        ratio("oc_max", "Largest O/C", "0: no limit"),
        ratio("hc_min", "Smallest H/C", "0: no limit"),
        ratio("hc_max", "Largest H/C", "0: no limit"),
        Param::boolean("count_first", "Count the first formula")
            .default_bool(false)
            .doc("On: a feature with several candidate formulas is counted with the one ranked first, marked as not unique with the number of candidates. Off: it is counted apart")
            .tip("Counts the first of several formulas, marked as not unique."),
    ];
    let csv = |name, format, title| Port::new(name, DataType::Report, title).format(format);
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table")
                .accepts(&[DataType::Report])
                .formats(&["csv:table", "mzfeat"])
                .requires(hr()),
            Port::new("formulas", DataType::Formulas, "Formulas of formula.ms1"),
        ],
        outs: vec![
            csv("samples", "csv:formula_class_samples", "Classes per file (CSV)"),
            csv("features", "csv:formula_class_features", "Class of each feature (CSV)"),
            Port::new("workbook", DataType::Report, "Both tables (Excel)"),
        ],
        params,
        runs_in: RunsIn {
            wasm: Some(UNTARGETED_WASM),
            wasm_ceiling_bytes: Some(UNTARGETED_CEILING),
            native: true,
        },
        errors: vec!["err.comp.element", "err.flow.format", "err.flow.formula.table"],
        ..attributio_step(
            "formula.classes",
            "Element classes",
            "Groups the features that have one formula by the elements it holds (CHO, CHNO and so on) and gives for each file the count, the summed area and the area-weighted O/C and H/C of each class; each feature also gets its double bond equivalents and, for CHO, 2O/C - H/C. A feature with several candidate formulas (unless you ask to count the first, marked as not unique) or none, or outside the limits you set, is counted apart. A class names elements, not a kind of compound.",
        )
    }
}

/// `formula.ms2`: explains the peaks of an MS2 spectrum with sub-formulas of the ion of a formula (`review::explain`, `ms2_engine::rearrange`).
pub(super) fn ms2() -> Step {
    Step {
        ins: vec![
            Port::new("spectra", DataType::Spectra, "MS2 spectra").requires(hr_ms2()),
            Port::new("formulas", DataType::Formulas, "Candidate formulas"),
        ],
        outs: vec![Port::new("formulas", DataType::Formulas, "Formulas with the peaks they explain")],
        params: vec![
            Param::number("ppm_ion", "Precursor tolerance")
                .min(0.0)
                .default_num(5.0)
                .unit("ppm")
                .doc("Precursor against the ion of the formula, the adduct with the smallest error of the polarity"),
            Param::number("ppm_frag", "Fragment tolerance")
                .min(0.0)
                .default_num(10.0)
                .unit("ppm")
                .doc("Fragment against a sub-formula of the ion (the MS2 tolerance of SIRIUS)"),
            Param::integer("max_subformulas", "Sub-formula limit")
                .min(1.0)
                .max(20_000_000.0)
                .default_num(3_000_000.0)
                .doc("Above this many sub-formulas the table is not built and the candidate explains no fragment; memory grows with the limit")
                .advanced(),
            Param::boolean("by_feature", "One order per feature")
                .default_bool(false)
                .doc("Writes the features of `formula.ms1` again, the candidates of each feature ordered with its most intense MS2 spectrum (spectra named by `spectra.ms2` with the feature table); a feature without a spectrum keeps its order. With 5 peaks or more, formulas the MS1 list lacks (F, Cl, Br, I too) are added from the fragments")
                .tip("Orders the candidates of each feature with its MS2 spectrum too.")
                .advanced(),
        ],
        algorithms: vec![subformula(), h_rearrangement()],
        default_algorithm: Some("subformula"),
        per_item: true,
        errors: vec!["error.memoryBudget"],
        ..attributio_step(
            "formula.ms2",
            "Formula from MS2",
            "Assigns to each cleaned peak the closest sub-formula of the ion of the candidate formula and gives the neutral losses. The score joins what the formula explains above chance, with the mass errors of the fragments, and the MS1 score of the candidate; a spectrum of few or unexplained peaks counts less. A sub-formula supports the FORMULA, never the structure: isomers share it.",
        )
    }
}

fn subformula() -> Algorithm {
    algorithm(
        "subformula",
        "Sub-formulas",
        "Closest sub-formula of the ion within ppm_frag (RDBE at least -0.5; a Na or K adduct keeps its cation in every fragment). The same peaks shifted by 20, 35 and 50 mDa in both directions are assigned again: the share explained by chance (decoy) is reported (review/explain.rs).",
        Status::Available,
    )
}

fn h_rearrangement() -> Algorithm {
    Algorithm {
        references: vec![Reference {
            doi: "10.1021/acs.analchem.6b00770",
            citation_key: "tsugawa2016hydrogen",
            note: "hydrogen rearrangements between the two sides of a bond break",
        }],
        ..algorithm(
            "h_rearrangement",
            "Hydrogen rearrangements",
            "A peak that no sub-formula explains is tried again shifted by +1, -1, +2 and -2 hydrogens, the fragment taking those hydrogens. Score = sum of intensity * (1 - 0.25 * |shift|) over the sum of intensities (attribute in ms2_engine/rearrange.rs). The penalty and the score are our choice, not those of MS-FINDER.",
            Status::Available,
        )
    }
}

/// `rt.predict`: the plausibility of the retention time of a candidate (`review::rtlogp`, `ms2_engine::rtpredict`).
pub(super) fn rt_predict() -> Step {
    Step {
        ins: vec![
            Port::new("candidates", DataType::Candidates, "Candidates with a structure").requires(hr()),
            // CSV files typed table; a .mzfeat stays accepted as the page wires one today
            Port::new("standards", DataType::Table, "Identified features of the campaign with their RT (CSV smiles,rt)")
                .formats(&["csv", "mzfeat"]),
            Port {
                optional: true,
                ..Port::new("queries", DataType::Table, "Observed RT of each query (CSV query,rt); absent: the rt of the hit")
                    .formats(&["csv", "mzfeat"])
            },
        ],
        outs: vec![Port::new("candidates", DataType::Candidates, "Candidates with the RT evidence")],
        params: vec![
            Param::text("parent", "Parent structure")
                .doc("SMILES of the parent compound: each candidate then gets delta_logp (Crippen) against it"),
            Param::number("parent_rt", "Parent RT")
                .min(0.0)
                .unit("min")
                .doc("With a parent: the direction of the RT change (rt_dir) and whether it agrees with delta_logp (rt_dir_agrees)"),
            Param::number("polarity_margin", "logP margin")
                .min(0.0)
                .default_num(0.3)
                .doc("A change of logP within this margin gives no direction"),
            Param::number("rt_margin", "RT margin")
                .min(0.0)
                .default_num(0.2)
                .unit("min")
                .doc("A change of RT within this margin gives no direction"),
            Param::choice("phase", "Phase", &["auto", "reversed", "hilic", "other", "unknown"])
                .default_str("auto")
                .doc("How the column separates, to read a later product as less polar (reversed) or more polar (hilic); other or unknown: no direction. auto: the column text, else the gradient, else unknown (no direction)")
                .tip("Reversed: later is less polar; HILIC: later is more polar.")
                .advanced(),
            Param::text("column", "Column")
                .doc("The column as the method names it (e.g. ACQUITY BEH C18, ZIC-HILIC); with phase auto it decides the phase")
                .advanced(),
            Param::choice("order", "Order", &["none", "residual"])
                .default_str("none")
                .doc("residual: within each query the candidates with the smallest |residual| first; a candidate without a prediction last"),
            Param::boolean("drop_outside", "Drop outside the window")
                .default_bool(false)
                .doc("On: the candidates whose RT falls outside the window are removed (logp_window only)"),
        ],
        algorithms: vec![logp_window(), forest()],
        default_algorithm: Some("logp_window"),
        per_item: true,
        errors: vec!["error.memoryBudget"],
        ..attributio_step(
            "rt.predict",
            "RT plausibility",
            "Compares the retention time of a candidate with what the campaign's own confident identifications predict. A warning aid that ranks or doubts a candidate: it never applies a level and does not tell isomers apart.",
        )
    }
}

fn logp_window() -> Algorithm {
    Algorithm {
        params: vec![
            Param::number("rt_logp_k", "Window width")
                .min(0.0)
                .default_num(3.0)
                .doc("Prediction window = plus or minus this many times the residual MAD"),
            Param::number("rt_logp_floor", "Window floor")
                .min(0.0)
                .default_num(0.0)
                .unit("min")
                .doc("0 = 3 %B with a gradient, 1.0 min without"),
            Param::number("lc_dwell_min", "Gradient delay")
                .min(0.0)
                .default_num(0.0)
                .unit("min")
                .doc("Dwell volume over flow, used with the gradient: the compound is taken to meet the %B of the gradient this long before its RT")
                .advanced(),
            Param::text("lc_gradient", "Gradient")
                .doc("The %B profile as t:%B pairs separated by semicolons (minutes, ascending), e.g. 0:5;10:95;12:95. Given: the window is fitted on the largest %B met, so rt_pred, rt_resid and the window are in %B (rt_unit) and the floor 0 means 3 %B; empty: the fit is on the RT in minutes")
                .advanced(),
            Param::boolean("rt_logp_terms", "Score terms")
                .default_bool(false)
                .advanced()
                .doc("On: the check also writes its residual as a sum of named terms (observed value, intercept, one term per descriptor) and the key of its formula in the Theory; the residual itself does not change"),
        ],
        ..algorithm(
            "logp_window",
            "RT against logP",
            "Calibrates RT against the logP of the Level 1 and robust Level 2a features of one polarity, one logP source per fit, at least 15 calibrants (MIN_N), and checks a candidate against the window (calibrate and check in crates/mzlab-feat/src/attributio/review/rtlogp.rs).",
            Status::Available,
        )
    }
}

fn forest() -> Algorithm {
    Algorithm {
        references: vec![
            Reference {
                doi: "10.1023/A:1010933404324",
                citation_key: "breiman2001random",
                note: "regression forest: bootstrap samples, random split search",
            },
            Reference {
                doi: "10.1021/ci100050t",
                citation_key: "rogers2010extended",
                note: "circular (Morgan) fingerprint of the structure graph",
            },
        ],
        applicability: Applicability {
            resolution: vec!["hr"],
            note: "At least 10 standards whose structure is read; the model follows the column and gradient of the campaign",
            ..Applicability::default()
        },
        params: vec![Param::integer("seed", "Seed")
            .min(0.0)
            .default_num(42.0)
            .doc("Seed of the bootstrap; 100 trees over a 2048-bit fingerprint of radius 2 (N_TREES, N_BITS)")
            .advanced()],
        ..algorithm(
            "forest",
            "Random forest",
            "Random forest of regression trees on a Morgan-type fingerprint with our own hash (not the bits of RDKit), trained on the standards of the campaign (RtModel in ms2_engine/rtpredict.rs).",
            Status::Available,
        )
    }
}
