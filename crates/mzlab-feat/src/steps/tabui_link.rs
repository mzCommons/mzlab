//! `tp.link`, `tp.position`, `tp.network` and `tp.review`: the MS2 of a product row, the place of its modification and the network of the products. The parameters
//! are the constants of `interp::ms2link`, `interp::site` and `network::NetworkParams`, compared with the code in `tests/steps_tabui_parity.rs` (feature `interp`).

use mzlab_core::step::{
    Algorithm, Applicability, DataType, Facets, Param, Port, Reference, Status, Step,
};

use super::tabui::{
    algorithm, any_resolution, tabui_step, INTERP_CEILING, INTERP_WASM, TABLE_CEILING, TABLE_WASM,
};

/// `tp.link` (version 2): the series searched for the hypotheses, the view of the products (`tp/2`) and the interpretation of each row (`interp/1`):
/// every DDA MS2 of the series linked to a row, with the purity of the isolation, and the comparison with the parent. Version 1 took the MS2 as an MGF
/// and could not run: the engine reads the `.mzidx` of the series, the roles of the files and the parent.
pub(super) fn link() -> Step {
    Step {
        version: 2,
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table of the series, made by this plan").requires(any_resolution()).lineage(),
            Port::new("samples", DataType::Samples, "Roles and times of the files (treated, t0, blanks, infusion)"),
            Port::new("parent", DataType::Structure, "Parent compound: formula or SMILES, with its retention time"),
            Port::new("index", DataType::Mzidx, "Scan index of each file of the series, in the order of the table").many().requires(Facets {
                resolution: vec!["hr", "lr"],
                ms_levels: vec![2],
                ..Facets::default()
            }),
            Port::new("hypotheses", DataType::Transform, "Hypotheses of the parent (tp.generate)"),
            Port {
                optional: true,
                ..Port::new("rules", DataType::Transform, "Rule file (regole_tp/3) the hypotheses were made with")
            },
        ],
        outs: vec![
            Port::new("tp", DataType::Tp, "Table with the view of the products and, for each row, its modification, linked MS2 and comparison with the parent"),
            Port::new("pairing", DataType::Report, "Every automatic choice of the pairing of the samples with the files: a sample left out, a role proposed from a name (tp-pairing/1)").format("tp-pairing/1"),
        ],
        params: vec![
            Param::choice_num("polarity", "Polarity", &[1.0, -1.0])
                .default_num(1.0)
                .doc("Polarity of the series: the adduct of the parent and the MS1 scans read for the purity"),
            Param::number("select_ppm", "Isolation centre")
                .min(0.0)
                .default_num(10.0)
                .unit("ppm")
                .doc("An MS2 scan belongs to a row when its isolation centre is within this many ppm of the m/z of the row"),
            Param::number("purity_ppm", "Purity window")
                .min(0.0)
                .default_num(5.0)
                .unit("ppm")
                .advanced(),
            Param::number("purity_min", "Lowest purity")
                .min(0.0)
                .max(1.0)
                .default_num(0.8)
                .doc("A scan below this purity is chimeric and does not vote"),
            Param::number("match_ppm", "Formula tolerance")
                .min(0.0)
                .default_num(5.0)
                .unit("ppm")
                .doc("Tolerance of the modification (neutral formula change) and of the comparison of the fragments with the parent")
                .advanced(),
            Param::number("min_score", "Lowest score of a product")
                .doc("Every row that formed is ranked by how much its best formula looks like a product of the parent (pieces of its structure, mass error, fragments and neutral losses in common with its MS2); the rows from this score up are products, found by a rule or not. Empty: the value of the engine")
                .tip("Rows from this score up are products; empty uses the value of the engine."),
            Param::number("parent_rt", "Parent RT")
                .min(0.0)
                .unit("min")
                .doc("Retention time of the parent row: of the rows with its m/z the nearest one is taken. Given, it replaces the time of the parent file. Empty: the time of the file, else the row chosen by area")
                .tip("Time of the parent row; empty uses the parent file, else the largest area."),
            Param::number("mass_unc", "Mass calibration uncertainty")
                .min(0.0)
                .unit("ppm")
                .doc("Uncertainty of the mass calibration of the files, for instance the residual of a calibration check. A wider window than 5 ppm follows it, and of the rows of the parent mass those whose error fits it come first; the error of each is in the record of the choice. Empty: the quality check of the run measures it when the parent choice depends on it and enough reference ions are found, else a 5 ppm window with no ranking by mass; a value you write always wins")
                .tip("Empty: measured from the run when it helps; a value you give wins."),
        ],
        algorithms: vec![pooled_ms2(), isomer_traces()],
        default_algorithm: Some("pooled_ms2"),
        references: vec![
            Reference {
                doi: "10.1186/s13321-020-00477-w",
                citation_key: "helmus2021patroon",
                note: "components linking a parent and its products by MS2 similarity",
            },
            Reference {
                doi: "10.1021/ci990307l",
                citation_key: "wildman1999prediction",
                note: "Crippen logP of the structure of an imported product (logp_pred)",
            },
        ],
        ..tabui_step(
            "tp.link",
            "Link MS2 of products",
            "Gives each row that passes the filters the modification it carries (formula change from the parent and isotope check of the MS1 at the apex), every DDA MS2 of its series with the purity of the isolation, and the comparison of the fragments with the MS2 and the MSn tree of the parent. Evidence for the chemist: it never names the product.",
            INTERP_WASM,
            INTERP_CEILING,
        )
    }
}

fn pooled_ms2() -> Algorithm {
    algorithm(
        "pooled_ms2",
        "Pooled MS2 of the series",
        "Pools the clean scans whose isolation centre lies on the row into one consensus spectrum (select and consensus in crates/mzlab-feat/src/interp/ms2link.rs, as mzFinder pools the MS2).",
        Status::Available,
    )
}

fn isomer_traces() -> Algorithm {
    Algorithm {
        params: vec![
            Param::number("iso_corr", "Fragment correlation")
                .min(-1.0)
                .max(1.0)
                .default_num(0.5)
                .doc("Correlation between the traces of two fragments below which they belong to different isomers"),
            Param::integer("iso_min_scans", "Fewest clean scans")
                .min(1.0)
                .default_num(4.0),
            Param::integer("iso_fragments", "Fragments compared")
                .min(2.0)
                .default_num(5.0),
        ],
        applicability: Applicability {
            ms_levels: vec![2],
            note: "A row with fewer clean scans than the minimum is not split",
            ..Applicability::default()
        },
        ..algorithm(
            "isomer_traces",
            "Isomers from the fragment traces",
            "Compares the traces of the strongest fragments across the scans of one row and says when two groups of fragments rise and fall apart, so two isomers co-elute under one row.",
            Status::Available,
        )
    }
}

/// `tp.position`: the classes of sites of the parent compatible with the MS2 of a product (`interp::site`, `chem::positions`, `posiz/1`).
pub(super) fn position() -> Step {
    Step {
        ins: vec![
            // HR only: the fragments are matched at 5 ppm (`interp::site`), so unit-resolution data would find no site instead of being refused
            Port::new("tp", DataType::Tp, "Product row with its consensus MS2").requires(Facets { resolution: vec!["hr"], ..Facets::default() }),
            Port::new("parent", DataType::Structure, "Parent compound with its structure"),
        ],
        outs: vec![Port::new("sites", DataType::Transform, "Classes of sites with their support and the declared confidence")],
        params: vec![
            Param::number("match_ppm", "Fragment tolerance")
                .min(0.0)
                .default_num(10.0)
                .unit("ppm")
                .doc("Matching of the fragments with the cleavages of the parent (HR spectra)"),
            Param::number("min_rel", "Informative fragment")
                .min(0.0)
                .max(100.0)
                .default_num(5.0)
                .unit("%")
                .doc("A fragment is informative from this share of the base peak, if its formula is within 5 ppm"),
            Param::integer("min_informative", "Fewest informative fragments")
                .min(1.0)
                .default_num(3.0)
                .doc("Fewer informative fragments cannot tell one class from the others"),
            Param::number("margin", "Margin of the lead")
                .min(0.0)
                .default_num(2.0)
                .doc("Log-likelihood units a class must lead the second by to be called alone: two fragments' worth of evidence"),
        ],
        algorithms: vec![msn_tree(), cleavage_likelihood()],
        default_algorithm: Some("msn_tree"),
        per_item: true,
        references: vec![Reference {
            doi: "10.1007/s11419-018-0410-4",
            citation_key: "murakami2018differentiation",
            note: "an MS3 fragment that carries the modification separates positional isomers",
        }],
        ..tabui_step(
            "tp.position",
            "Modification position",
            "Says which classes of sites of the parent the MS2 of a product is compatible with, never which site it is: classes are excluded, supported or undistinguished, the sublevel is 3a only when at least one class is excluded and at most three remain, and the rest is 3b. The reactivity of the parent is shown beside as a prior and does not decide.",
            INTERP_WASM,
            INTERP_CEILING,
        )
    }
}

fn msn_tree() -> Algorithm {
    Algorithm {
        references: vec![Reference {
            doi: "10.1007/s11419-018-0410-4",
            citation_key: "murakami2018differentiation",
            note: "MSn of positional isomers",
        }],
        applicability: Applicability {
            needs: vec!["ms2"],
            note: "Votes from the MSn tree of the product when it was recorded (source tree)",
            ..Applicability::default()
        },
        ..algorithm(
            "msn_tree",
            "Votes of the MSn tree",
            "The likelihood of each class is read from the fragments of the MSn tree that carry the modification (votes_of in crates/mzlab-feat/src/interp/site.rs).",
            Status::Available,
        )
    }
}

fn cleavage_likelihood() -> Algorithm {
    Algorithm {
        params: vec![
            Param::number("ll_support", "Supported fragment")
                .min(0.0)
                .default_num(1.0)
                .doc("Log-likelihood a fragment that a cleavage explains adds to a class"),
            Param::number("ll_against", "Unexplained peak")
                .min(0.0)
                .default_num(2.0)
                .doc("Cost of a peak a class cannot explain, twice the support: a wrong site is worse than an undecided one"),
        ],
        references: vec![Reference {
            doi: "10.1021/ac9911692",
            citation_key: "ramanathan2000liquid",
            note: "aliphatic OH loses water more than phenol; N-oxides give [M+H-O]+: observed losses are evidence shown, not a filter",
        }],
        ..algorithm(
            "cleavage_likelihood",
            "Likelihood from the cleavages",
            "Without the tree, the likelihood of a class is built from the cleavages of the parent that explain the peaks of the MS2 (match_spectrum in crates/mzlab-feat/src/chem/positions.rs).",
            Status::Available,
        )
    }
}

/// `tp.network`: the parent and the accepted products as columns by step, with an arc for every rule that takes one ion formula to another (`rete/1`).
pub(super) fn network() -> Step {
    Step {
        ins: vec![
            Port::new("tp", DataType::Tp, "Rows with their modification and the MS2 compared with the parent (interp/1)").requires(any_resolution()),
            Port::new("table", DataType::Table, "Feature table with the view of the products (tp/2)").requires(any_resolution()).accepts(&[DataType::Tp]),
            Port {
                optional: true,
                ..Port::new("samples", DataType::Samples, "Roles and times of the files (samples/1), for the time course")
            },
        ],
        outs: vec![Port::new("network", DataType::Transform, "Nodes in columns by step and arcs with the rule, the MS2 evidence and the reason")],
        params: vec![
            Param::number("ppm", "Mass tolerance of an arc")
                .min(0.0)
                .default_num(10.0)
                .unit("ppm")
                .doc("Largest error of the observed difference of m/z against the mass of the change of formula"),
            Param::integer("min_fragments", "Fewest shared fragments")
                .min(0.0)
                .default_num(0.0)
                .doc("An arc from the parent whose MS2 was compared is kept with at least this many fragments in common, equal or shifted; 0 keeps every arc"),
        ],
        algorithms: vec![rule_arcs()],
        default_algorithm: Some("rule_arcs"),
        ..tabui_step(
            "tp.network",
            "Product network",
            "Draws the parent and the accepted products in columns by the number of steps from the parent, with an arc wherever a rule of the transformation table takes the ion formula of one to that of another. The source of an arc is the product that peaks first; an arc from the parent carries the fragments of the MS2 that are equal or shifted by the change. The network raises no level.",
            TABLE_WASM,
            TABLE_CEILING,
        )
    }
}

fn rule_arcs() -> Algorithm {
    algorithm(
        "rule_arcs",
        "Arcs by the rules of the table",
        "One arc per pair of ions, from the one that peaks first, for the rule whose change of formula joins them (crates/mzlab-feat/src/netarcs.rs, shared with the network of mzFinder).",
        Status::Available,
    )
}

/// `tp.review`: the level and the note the chemist decides for each row of the table of the products, checked with the rules of the levels (`interp::review`, `review/2`, with the actor of each).
pub(super) fn review() -> Step {
    Step {
        ins: vec![
            Port::new("tp", DataType::Tp, "Rows with the level the interpretation proposes (interp/1)").requires(any_resolution()),
            Port::new("decisions", DataType::Transform, "The decisions by row (tpdec/2): level, note and who decided, kept with the plan"),
        ],
        outs: vec![Port::new("review", DataType::Transform, "Each decision with its row, the proposed level and whether the rules of the levels allow it")],
        algorithms: vec![level_rules()],
        default_algorithm: Some("level_rules"),
        ..tabui_step(
            "tp.review",
            "Decide the levels",
            "Keeps what the chemist decides for each row: a level, a note of up to 200 characters, or not a TP. The programme proposes and shows the evidence; a decision is allowed by the rules of the levels (2b only on a row proposed at 2a, 3a, 3b or 4; 1 only with a standard marked) and a refused one is listed with its reason and not counted. Only the user changes a user decision. It decides nothing by itself.",
            INTERP_WASM,
            INTERP_CEILING,
        )
    }
}

fn level_rules() -> Algorithm {
    algorithm(
        "level_rules",
        "Rules of the levels",
        "The rules of LIVELLI.decide in mzlab/web/livelli.js, checked against the proposed level of each row (refusal in crates/mzlab-feat/src/interp/review.rs); rows are matched by m/z at 0.0001 and RT at 0.05 min.",
        Status::Available,
    )
}
