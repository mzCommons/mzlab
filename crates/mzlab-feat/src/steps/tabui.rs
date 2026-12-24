//! The `step/1` descriptors of the Tabui chain (`package: tabui`): `tp.generate` and `tp.filter` here, `tp.link`, `tp.position` and `tp.network` in `tabui_link.rs`, `structure.render` and `structure.draw` in `tabui_draw.rs`
//! (`structure.reactivity` is owned by `mzlab-chem`, which this crate cannot see). The defaults of `tp.generate` are read from `HypoParams::default()`;
//! the constants of the `interp` feature are compared in `tests/steps_tabui_parity.rs`. Nothing here is called by a `.wasm`.

use mzlab_core::step::{
    Algorithm, Applicability, DataType, Facets, Param, Port, Reference, RunsIn, Status, Step,
};

use crate::hypo::{HypoParams, ADDUCTS};

pub(super) use super::suspects::suspects;
pub(super) use super::tabui_draw::{draw, render};
pub(super) use super::tabui_link::{link, network, position, review};

/// The `.wasm` that runs the hypotheses (the `hr` group of mzFinder) and its fixed ceiling in bytes (`limit_hr` of `tools/build_feat_wasm.sh`).
const HR_WASM: &str = "hr";
const HR_CEILING: u64 = 1_212_416;
/// The `.wasm` of the interpretation of the rows (`limit_interp`).
pub(super) const INTERP_WASM: &str = "interp";
pub(super) const INTERP_CEILING: u64 = 512_000;
/// The `.wasm` of the table of mzFinder (`limit_table`), which carries the network of the products (`rete_build`).
pub(super) const TABLE_WASM: &str = "table";
pub(super) const TABLE_CEILING: u64 = 614_400;

/// Every step of the Tabui chain of `mzlab-feat`, in the order of the chain.
pub fn registry() -> Vec<Step> {
    vec![
        generate(),
        suspects(),
        filter(),
        link(),
        position(),
        network(),
        review(),
        render(),
        draw(),
    ]
}

/// A step of the `tabui` package that runs in the given `.wasm`.
pub(super) fn tabui_step(
    id: &'static str,
    title: &'static str,
    doc: &'static str,
    wasm: &'static str,
    ceiling: u64,
) -> Step {
    Step {
        package: "tabui",
        runs_in: RunsIn {
            wasm: Some(wasm),
            wasm_ceiling_bytes: Some(ceiling),
            native: true,
        },
        ..Step::core(id, title, doc)
    }
}

/// Scan data of either resolution: the tp.* steps read nominal masses at unit resolution (`nominal`, `mzlab_feat::nature`) and are proven on both.
pub(super) fn any_resolution() -> Facets {
    Facets {
        resolution: vec!["hr", "lr"],
        ..Facets::default()
    }
}

/// An algorithm at version 1 without references or parameters; the caller fills them with struct update syntax.
pub(super) fn algorithm(
    id: &'static str,
    title: &'static str,
    doc: &'static str,
    status: Status,
) -> Algorithm {
    Algorithm {
        id,
        version: 1,
        title,
        doc,
        references: Vec::new(),
        applicability: Applicability::default(),
        params: Vec::new(),
        status,
    }
}

/// `auto` and the adducts of `hypo::ADDUCTS`.
fn adduct_choices() -> Vec<&'static str> {
    std::iter::once("auto").chain(ADDUCTS).collect()
}

/// The parameters of `tp.generate` (defaults from `HypoParams::default()`).
fn generate_params(d: &HypoParams) -> Vec<Param> {
    vec![
        Param::choice_num("polarity", "Polarity", &[1.0, -1.0]).default_num(f64::from(d.polarity)),
        Param::choice("adduct", "Adduct", &adduct_choices())
            .default_str("auto")
            .doc("Ion the products are searched as; auto follows the polarity"),
        Param::integer("max_steps", "Chained reactions")
            .min(1.0)
            .max(4.0)
            .default_num(f64::from(d.max_steps))
            .doc("Most reactions chained from the parent; one hypothesis per net change of formula, the fewest steps first"),
        Param::integer("max_per_generation", "Most per generation")
            .min(0.0)
            .default_num(d.max_per_generation as f64)
            .doc("Most net formulas one generation keeps, the best prediction level first; 0 means no cap")
            .advanced(),
        Param::boolean("rule_network", "Reaction network")
            .default_bool(d.rule_network)
            .doc("A step may use the functional groups an earlier step of the same path made, not only those of the parent: an aldehyde made by one reaction is oxidised by the next. Needs the structure of the parent")
            .tip("Lets a reaction use what the one before it made.")
            .advanced(),
        Param::boolean("generation_log", "Log the generations")
            .default_bool(d.generation_log)
            .doc("Writes the rules used and the formulas formed per generation in the registry (written also when a cap is set)")
            .advanced(),
        Param::number("min_mz", "Lowest m/z")
            .min(0.0)
            .default_num(d.min_mz)
            .unit("m/z"),
        Param::integer("max_suspects", "Most suspects")
            .min(0.0)
            .default_num(d.max_suspects as f64)
            .doc("Hypotheses taken from the suspect index, the best supported first; the number left out is written in the registry")
            .advanced(),
        Param::boolean("other_polarity", "Other polarity too")
            .default_bool(d.other_polarity)
            .doc("Expected members of a family in the other polarity too ([M-H]- of a positive base and the reverse)")
            .advanced(),
        Param::boolean("formula_filter", "Formula filter")
            .default_bool(d.formula_filter)
            .doc("Keeps only hypotheses reachable from the parent in filter_steps rule steps whose expected M+2/M is within m2_tol of the parent's; the counts of what it left out are written in the registry")
            .tip("Keeps only hypotheses reachable from the parent in a few steps with a consistent M+2/M.")
            .advanced(),
        Param::integer("filter_steps", "Filter: most steps")
            .min(1.0)
            .max(4.0)
            .default_num(f64::from(d.filter_steps))
            .doc("Most rule steps from the parent for a hypothesis to stay (formula filter on)")
            .advanced(),
        Param::number("m2_tol", "Filter: M+2/M tolerance")
            .min(0.0)
            .default_num(d.m2_tol)
            .doc("Largest difference between the expected M+2/M of a hypothesis and the reference ratio (formula filter on)")
            .advanced(),
        Param::number("m2_ref", "Filter: observed parent M+2/M")
            .min(0.0)
            .doc("Observed M+2/M of the parent (for example from raw isotopes); without it the ratio of the parent's formula is used")
            .advanced(),
        Param::boolean("nominal", "Unit resolution")
            .default_bool(d.nominal)
            .doc("Two formulas of the same nominal m/z and adduct are one hypothesis, the others its alternatives")
            .advanced(),
    ]
}

/// The inputs of `tp.generate`: the parent, and five optional ones (families already found, a rule file, scan indexes, imported compounds, an observed M+2/M).
fn generate_ins() -> Vec<Port> {
    let optional = |p: Port| Port {
        optional: true,
        ..p
    };
    vec![
        Port::new("parent", DataType::Structure, "Parent compound: a text file with one formula or SMILES (e.g. C9H10O3, or CCO for the rules with groups)"),
        optional(Port::new("features", DataType::Table, "Feature table (families already found)")),
        optional(Port::new("rules", DataType::Transform, "Rule file (regole_tp/3) that replaces the bundled rules; edit a copy of TP_Mine/data/regole_tp_3.json")),
        optional(Port::new("index", DataType::Mzidx, "Scan index of each file: gives the polarity and the unit resolution the plan leaves unwritten").many()),
        optional(Port::new("imported", DataType::Structure, "Imported compounds: a BioTransformer output CSV or an imported/1 list; each keeps its provenance").many()),
        optional(Port::new("isotopes", DataType::Structure, "Observed parent M+2/M: one raw-isotopes/1 record of raw isotopes, its R2 is m2_ref")),
    ]
}

/// `tp.generate`: the ions that the chemistry says could be there (`hypo::generate`, registry `hypotheses/3`). A place to look, never a verdict.
fn generate() -> Step {
    let d = HypoParams::default();
    Step {
        ins: generate_ins(),
        outs: vec![Port::new("hypotheses", DataType::Transform, "Hypotheses: formula, m/z, adduct, source and weakest prediction level")],
        params: generate_params(&d),
        algorithms: vec![rule_chain()],
        default_algorithm: Some("rule_chain"),
        errors: Vec::new(),
        references: vec![Reference {
            doi: "10.1186/s13321-020-00477-w",
            citation_key: "helmus2021patroon",
            note: "transformation products generated from a parent and screened as suspects in a non-target workflow",
        }],
        ..tabui_step(
            "tp.generate",
            "Hypotheses of products",
            "Lists the ions that the chemistry says could be there, each with the source that proposed it: the parent times the photocatalytic rules (one or two steps), the offline suspect index, the expected members of the families already found, and lists the user typed or imported. One pass, fixed order, byte-identical on every run. A hypothesis is a place to look and what the search finds is graded afterwards.",
            HR_WASM,
            HR_CEILING,
        )
    }
}

fn rule_chain() -> Algorithm {
    Algorithm {
        applicability: Applicability {
            note: "Rules with groups need the structure of the parent; without it the fallback rules are used",
            ..Applicability::default()
        },
        ..algorithm(
            "rule_chain",
            "Rules, suspects, families and lists",
            "Parent times the rules of TP_Mine/data/regole_tp_3.json (profile of the campaign), merged with the other sources by net formula change; ids follow the order of m/z (crates/mzlab-feat/src/hypo/sources.rs). Prediction level 2 literature, 3 class, 4 generic.",
            Status::Available,
        )
    }
}

/// `tp.filter` (version 2): the five filters that hide a row of the table of the products, and the decoys that count the matches by chance
/// (`interp::filters`), read again under the thresholds of the plan from the table that `tp.link` interpreted (`interp::refilter`). Version 1 took the
/// feature table alone, which does not hold what F5 and the decoys read.
fn filter() -> Step {
    Step {
        version: 2,
        ins: vec![
            Port::new("tp", DataType::Tp, "Table of the products with the interpretation of its rows (tp.link)").requires(any_resolution()),
            Port::new("hypotheses", DataType::Transform, "Hypotheses of the parent (tp.generate): the rule masses of the decoys and the masses F5 compares with"),
        ],
        outs: vec![Port::new("table", DataType::Table, "Registry filtri/1: the rows hidden by each of F1-F5 and the decoys that passed").format("filtri/1")],
        params: vec![
            Param::number("tol_min", "Lowest formula tolerance")
                .min(0.0)
                .default_num(3.0)
                .unit("ppm")
                .doc("Floor of the tolerance of a formula; the tolerance of a file is its measured error, kept between the two"),
            Param::number("tol_max", "Highest formula tolerance")
                .min(0.0)
                .default_num(5.0)
                .unit("ppm"),
            Param::number("decoy_step", "Decoy mass defect")
                .min(0.0)
                .default_num(0.0137)
                .unit("Da")
                .advanced(),
            Param::integer("decoy_k", "Decoys per rule")
                .min(0.0)
                .default_num(5.0)
                .advanced(),
            Param::number("decoy_ppm", "Decoy tolerance")
                .min(0.0)
                .default_num(10.0)
                .unit("ppm")
                .doc("A decoy lies beyond this many ppm of every true delta, and a row matches a decoy within it")
                .advanced(),
        ],
        algorithms: vec![stages()],
        default_algorithm: Some("stages"),
        references: vec![Reference {
            doi: "10.1038/nmeth1019",
            citation_key: "elias2007target",
            note: "decoys give the number of matches by chance",
        }],
        ..tabui_step(
            "tp.filter",
            "Filter products",
            "Hides a row for the first filter it fails: F1 peak quality, F2 isotopologue of another row, F3 as strong in the controls as in the treated samples, F4 constant ratio to the parent (in-source fragment or adduct), F5 formula error beyond the tolerance of the file. Rows are marked, not deleted. The decoys (rule deltas shifted by a mass defect) say how many matches are by chance.",
            INTERP_WASM,
            INTERP_CEILING,
        )
    }
}

fn stages() -> Algorithm {
    algorithm(
        "stages",
        "Five stages in a fixed order",
        "The first filter that hides the row wins (first_hidden in crates/mzlab-feat/src/interp/filters.rs); the registry filtri/1 holds the text and the counts of each stage.",
        Status::Available,
    )
}
