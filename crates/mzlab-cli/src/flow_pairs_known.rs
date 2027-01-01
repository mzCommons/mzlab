//! The check-OK / run-fail pairs of `flow_pairs_tests` the registry has today, the verdict of a pair and the report: kept apart so the harness stays readable.

use std::collections::BTreeSet;

/// The mismatches the registry has today, by consumer port, source and error key: the test fails on any other, and on one of these that is gone (drop it).
const KNOWN: &[(&str, &str)] = &[
    // `formula.classes` reads the formulas of `formula.ms1` only, and its CSV tables and workbook are Reports other steps refuse by their own rules.
    (
        "export.fbmn_bundle.groups <- formula.classes.features",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- formula.classes.samples",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- formula.classes.workbook",
        "err.flow.fbmn.groups",
    ),
    (
        "features.ms2_link.decisions <- formula.classes.workbook",
        "err.ms2links.decision",
    ),
    (
        "formula.classes.formulas <- formula.ms2.formulas",
        "err.flow.format",
    ),
    (
        "formula.classes.table <- formula.classes.workbook",
        "err.flow.formula.table",
    ),
    (
        "formula.classes.table <- table.compare.report",
        "err.flow.formula.table",
    ),
    (
        "formula.classes.table <- table.conditions.sheet",
        "err.flow.formula.table",
    ),
    (
        "formula.classes.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "formula.ms1.features <- formula.classes.workbook",
        "err.flow.formula.table",
    ),
    (
        "spectra.match.query <- formula.classes.workbook",
        "err.flow.match.format",
    ),
    (
        "spectra.msn_graph.molecules <- formula.classes.workbook",
        "err.flow.io",
    ),
    // `table.compare` runs without parameters now (time 0 is its reference, the blank is optional), so its report reaches its consumers, which refuse it by
    // their own rules; before, the step stopped on the missing `--ref` and hid these two pairs.
    (
        "features.ms2_link.decisions <- table.compare.report",
        "err.ms2links.decision",
    ),
    (
        "formula.ms1.features <- table.compare.report",
        "err.flow.formula.table",
    ),
    (
        "table.compare.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    // `export.fbmn_bundle.groups` reads the ionnet/1 JSON of `features.group` and its port names no format: any other Report passes the check and the run says `err.flow.fbmn.groups`.
    (
        "export.fbmn_bundle.groups <- export.annotations.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- export.fbmn_bundle.pairs",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- export.fbmn_bundle.quant",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- export.inclusion.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- export.mztab.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- export.table_csv.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- features.ms2_link.links",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- features.pair.pair",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- features.pair.pairs",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- features.table.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- features.union.targets",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- features.union.union",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.background.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.compare.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.halogen.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.kinetic_class.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.kmd.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.plausible.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.stats.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.trend.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- tp.link.pairing",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- tp.pillars.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    // `table.kinetic_class.features` is made only with `columns` on (opt-in: the default run writes the report alone and no existing bytes change), so a plan that
    // wires it and leaves `columns` off passes the check and finds no port at run; the step documents it (`high-resolution-statistics.md`).
    (
        "export.annotations.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "export.inclusion.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "export.mztab.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "export.table_csv.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "features.ms2_link.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "features.group.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "features.pair.neg <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "features.pair.pos <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "features.union.blanks <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "features.union.table <- table.kinetic_class.features",
        "err.union.empty",
    ),
    (
        "formula.ms1.features <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "spectra.chimeric.features <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.filter.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.kinetic_class.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.halogen.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.kmd.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.trend.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.match.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.plausible.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    (
        "table.stats.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
    // `table.conditions` reads and writes what its siblings above do: a report and its CSV, which these consumers refuse by their own rules.
    (
        "export.fbmn_bundle.groups <- table.conditions.report",
        "err.flow.fbmn.groups",
    ),
    (
        "export.fbmn_bundle.groups <- table.conditions.sheet",
        "err.flow.fbmn.groups",
    ),
    (
        "formula.ms1.features <- table.conditions.sheet",
        "err.flow.formula.table",
    ),
    (
        "table.conditions.table <- table.kinetic_class.features",
        "err.flow.port.missing",
    ),
];

/// The pairs the formats of the ports close (`format` / `formats`, `err.flow.port.format`): the check refuses each, with that key.
const BY_FORMAT: &[&str] = &[
    "export.annotations.table <- tp.filter.table",
    "export.mztab.table <- tp.filter.table",
    "export.mztab.table <- tp.suspects.table",
    "export.table_csv.table <- tp.filter.table",
    "export.table_csv.table <- tp.suspects.table",
    "features.gapfill.table <- tp.filter.table",
    "features.group.table <- tp.filter.table",
    "spectra.chimeric.features <- tp.filter.table",
    "spectra.match.query <- export.annotations.report",
    "spectra.match.query <- export.inclusion.report",
    "spectra.match.query <- export.mztab.report",
    "spectra.match.query <- export.table_csv.report",
    "spectra.match.query <- features.table.report",
    "spectra.msn_graph.molecules <- ali.table",
    "spectra.msn_graph.molecules <- features.align.table",
    "spectra.msn_graph.molecules <- features.gapfill.table",
    "spectra.msn_graph.molecules <- gap.table",
    "spectra.msn_graph.molecules <- table of one sample",
    "spectra.msn_graph.molecules <- table with no row",
    "spectra.msn_graph.molecules <- table.filter.table",
    "table.filter.table <- tp.filter.table",
    "table.filter.table <- tp.suspects.table",
    "table.halogen.table <- tp.filter.table",
    "table.kinetic_class.table <- tp.suspects.table",
    "table.kmd.table <- tp.filter.table",
    "table.match.table <- tp.filter.table",
    "table.match.table <- tp.suspects.table",
    "table.plausible.table <- tp.filter.table",
    "table.stats.table <- tp.filter.table",
    "tp.link.table <- tp.filter.table",
];

/// The pairs refused by their data, not by the plan: a table of one file with the samples of six (`error.badSamples`). The check reads the plan
/// only, never the rows of a table, so these stay check-OK and must fail at run with that key: the run, not the check, is where they are caught.
const BY_DATA: &[(&str, &str)] = &[
    // the formulas of the plan name the rows of another table: the join by row id is a fact of the data
    (
        "formula.classes.table <- features.table.report",
        "error.badMzfeat",
    ),
    // the gap filling joins drifted rows (`join_gap`), the unfilled align table keeps them: formulas of one are not the rows of the other
    (
        "formula.classes.table <- ali.table",
        "error.badMzfeat",
    ),
    (
        "formula.classes.table <- features.align.table",
        "error.badMzfeat",
    ),
    (
        "formula.classes.table <- table of one sample",
        "error.badMzfeat",
    ),
    (
        "formula.classes.table <- table with no row",
        "error.badMzfeat",
    ),
    // a table of one sample has no time-0 column to be the default reference of `table.compare`
    (
        "table.compare.table <- table of one sample",
        "err.compare.selector",
    ),
    // a table of one sample has no two points in time for `table.trend`
    (
        "table.trend.table <- table of one sample",
        "err.trend.points",
    ),
    // the files of a table are matched by the sample name its columns record; a file named like no column is a fact of the data
    (
        "formula.ms1.features <- features.table.report",
        "err.flow.formula.file",
    ),
    ("formula.ms1.index <- mzML file", "err.flow.formula.file"),
    (
        "formula.ms1.index <- spectra.centroid.mzml",
        "err.flow.formula.file",
    ),
    (
        "export.mztab.table <- table of one sample",
        "error.badSamples",
    ),
    (
        "export.table_csv.table <- table of one sample",
        "error.badSamples",
    ),
    (
        "features.union.table <- table with no row",
        "err.union.empty",
    ),
    (
        "table.filter.table <- table of one sample",
        "error.badSamples",
    ),
    (
        "table.match.table <- table of one sample",
        "error.badSamples",
    ),
];

/// The pairs the lineage of the ports closes (`Port::lineage`, `err.flow.lineage`): a table file into a step that needs the table aligned in its plan.
const BY_LINEAGE: &[&str] = &[
    "features.gapfill.table <- table of one sample",
    "features.gapfill.table <- table with no row",
    "tp.link.table <- table of one sample",
    "tp.link.table <- table with no row",
];

/// Result of a consumer reading one source on one port.
pub(super) enum Verdict {
    Refused(String),
    Ran,
    /// The canonical input of the port fails too: the pair says nothing.
    Uncovered(String),
    Mismatch(String),
}

/// Writes the report and fails on a mismatch not in `KNOWN` or `BY_DATA`, on an entry of either that no longer fails with its key, and on a view the check refuses or the run fails.
pub(super) fn report_and_assert(verdicts: &[(String, Verdict)]) {
    let mut report = String::new();
    for (what, v) in verdicts {
        let (kind, why) = match v {
            Verdict::Refused(w) => ("refused by the check", w.as_str()),
            Verdict::Ran => ("ran", ""),
            Verdict::Uncovered(w) => ("not covered", w.as_str()),
            Verdict::Mismatch(w) => ("MISMATCH", w.as_str()),
        };
        report.push_str(&format!("{what}\t{kind}\t{why}\n"));
    }
    std::fs::write(std::env::temp_dir().join("mzlab_pairs_report.tsv"), &report).unwrap();
    let found: BTreeSet<(String, String)> = verdicts
        .iter()
        .filter_map(|(w, v)| match v {
            Verdict::Mismatch(e) => Some((w.clone(), e.clone())),
            _ => None,
        })
        .collect();
    let known: BTreeSet<(String, String)> = KNOWN
        .iter()
        .chain(BY_DATA)
        .map(|(w, e)| (w.to_string(), e.to_string()))
        .collect();
    let new: Vec<_> = found
        .difference(&known)
        .map(|(w, e)| format!("{w}: {e}"))
        .collect();
    let gone: Vec<_> = known
        .difference(&found)
        .map(|(w, e)| format!("{w}: {e}"))
        .collect();
    assert!(
        new.is_empty(),
        "check passes, run fails:\n{}",
        new.join("\n")
    );
    assert!(
        gone.is_empty(),
        "no longer a mismatch, drop it from KNOWN or BY_DATA:\n{}",
        gone.join("\n")
    );
    for (pairs, key) in [
        (BY_FORMAT, "err.flow.port.format"),
        (BY_LINEAGE, "err.flow.lineage"),
    ] {
        for want in pairs {
            let v = verdicts.iter().find(|(w, _)| w == want).map(|(_, v)| v);
            assert!(
                matches!(v, Some(Verdict::Refused(why)) if why.contains(key)),
                "{want}: not refused with {key}"
            );
        }
    }
    // the view of `table.filter` runs wherever the check takes a table
    for (w, v) in verdicts {
        if w.ends_with("<- table.filter.table") && !w.starts_with("spectra.msn_graph") {
            assert!(
                !matches!(v, Verdict::Mismatch(_) | Verdict::Refused(_)),
                "{w}"
            );
        }
    }
}
