//! What an external table loses on its way into a Flow result, said before anything is saved: what the readers did not take (`kept: false`) and what they
//! took but a feature table has no column for (`kept: true`, it stays in `import.json`). `code` is stable; `text` is the line of the CLI.

use mzlab_core::json::Out;

use super::join::NO_POLARITY;
use super::model::{Feature, Rec, Table, V};
use crate::aligned::{Aligned, CELL_ABSENT};

pub struct Loss {
    pub code: &'static str,
    pub count: usize,
    pub kept: bool,
    /// Columns (`FILE: COLUMN`), files or warnings, in the order they were met.
    pub names: Vec<String>,
}

/// The sentence of a code, after its count.
fn words(code: &str) -> &'static str {
    match code {
        "files" => "file(s) not used",
        "columns" => "column(s) not read",
        "lines" => "line(s) without an id, an m/z or a retention time",
        "no_ms2_names" => "name(s) that the program gives without a good MS2 match",
        "metadata" => "metadata line(s) not read",
        "unit" => "unit that is not a peak area: the numbers are the ones of the table",
        "raw_files" => "raw file(s) with no fingerprint in the table: the traces cannot be opened",
        "no_area" => "cell(s) with no area or a zero, read as no peak",
        "cell_state" => {
            "area(s) shown as detected: the table does not say which ones were gap-filled"
        }
        "cell_shape" => "peak(s) without height, width and retention time of their own",
        "repeated_samples" => "sample name(s) written twice: the last area is the one kept",
        "repeated_ids" => "external id(s) on more than one row",
        "polarity" => "table without a polarity: give it with --polarity",
        "annotation_rows" => "annotation row(s) that match no feature and name",
        "lipid_evidence" => "source lipid annotation(s) kept separately from identities",
        "lipid_rows" => "lipid annotation(s)",
        "library_rows" => "library match(es) of a feature that is not in the table",
        "propagated" => "name(s) propagated by the network",
        "spectra" => "MGF spectra not used (not MS2, of no row, or a second one of a row)",
        "structures" => "library structure(s) whose formula does not explain the precursor",
        "annotations" => "annotation(s): the row shows the name, with no mzLab level; scores, adducts and structures are apart",
        "analogues" => "match(es) with an analogue: never the name of a row",
        "ms2" => "MS2 spectra",
        "edges" => "network edge(s)",
        "components" => "row(s) with a network component",
        "groups" => "row(s) with a correlation group",
        "ion_identities" => "row(s) with an ion identity",
        "scans" => "row(s) with a number of MS2 scans",
        _ => "warning(s) of the reader",
    }
}

/// The metadata lines of an mzTab-M file that nobody read, by name.
fn metadata(t: &Table) -> Loss {
    Loss {
        code: "metadata",
        count: t.left.metadata.0,
        kept: false,
        names: t.left.metadata.1.clone(),
    }
}

/// The unit of the abundances, when it is not a peak area.
fn unit(t: &Table) -> Loss {
    Loss {
        code: "unit",
        count: usize::from(t.left.unit.is_some()),
        kept: true,
        names: t.left.unit.iter().cloned().collect(),
    }
}

/// The losses of `t` as it became `a`, those that are lost for good first; a code with nothing to say is left out.
pub fn losses(t: &Table, a: &Aligned, repeated: usize) -> Vec<Loss> {
    let stat = |k: &str| t.stat_of(k).unwrap_or(0.0) as usize;
    let rows = |f: &dyn Fn(&Feature) -> bool| t.features.iter().filter(|x| f(x)).count();
    let anns = |f: &dyn Fn(&Rec) -> bool| {
        t.features
            .iter()
            .flat_map(|x| &x.ann)
            .filter(|x| f(x))
            .count()
    };
    let columns: Vec<String> = t
        .left
        .columns
        .iter()
        .flat_map(|(file, c)| c.iter().map(move |c| format!("{file}: {c}")))
        .collect();
    let peaks = a.state.iter().filter(|&&s| s != CELL_ABSENT).count();
    let told = t.features.iter().any(|f| f.detected.is_some());
    let with_ms2 = rows(&|f| f.ms2.is_some());
    let analogue = |r: &Rec| matches!(r.get("analog"), Some(V::Bool(true)));
    let spare = if t.stat_of("mgfBlocks").is_some() {
        stat("mgfBlocks").saturating_sub(with_ms2)
    } else {
        0
    };
    // said by `polarity`
    let warnings: Vec<String> = t
        .warnings
        .iter()
        .filter(|w| *w != NO_POLARITY)
        .cloned()
        .collect();
    let one = |code, count, kept| Loss {
        code,
        count,
        kept,
        names: vec![],
    };
    let list = |code, names: &[String]| Loss {
        code,
        count: names.len(),
        kept: false,
        names: names.to_vec(),
    };
    // the lipids of the full table are not lines of the annotations file
    let beside = stat("lipidRowsDropped") + stat("lipidRowsRetained") - stat("lipidRowsInTable");
    let mut all = vec![
        list("files", &t.ignored),
        list("columns", &columns),
        one("lines", t.left.lines, false),
        metadata(t),
        unit(t),
        one("raw_files", t.samples.len(), false),
        one("no_area", a.state.len() - peaks, false),
        one("cell_state", if told { 0 } else { peaks }, false),
        one("cell_shape", peaks, false),
        one("repeated_samples", repeated, false),
        one("repeated_ids", t.features.len() - t.by_id.len(), true),
        one("polarity", usize::from(t.pol == 0), false),
        one(
            "annotation_rows",
            stat("annotationRows").saturating_sub(stat("annotationsMerged") + beside),
            false,
        ),
        one("no_ms2_names", t.left.unproven, false),
        one("lipid_evidence", stat("lipidRowsRetained"), true),
        one("lipid_rows", stat("lipidRowsDropped"), false),
        one("library_rows", stat("gnpsUnmatched"), false),
        one("propagated", stat("gnpsPropagated"), false),
        one("spectra", spare, false),
        one("structures", stat("unreliableStructures"), false),
        one("annotations", anns(&|r| !analogue(r)), true),
        one("analogues", anns(&analogue), true),
        one("ms2", with_ms2, true),
        one("edges", t.edges.len(), true),
        one("components", rows(&|f| f.component.is_some()), true),
        one("groups", rows(&|f| f.group.is_some()), true),
        one("ion_identities", rows(&|f| f.iin.is_some()), true),
        one("scans", rows(&|f| f.n_scans.is_some()), true),
        list("warnings", &warnings),
    ];
    all.retain(|l| l.count > 0);
    all
}

pub fn write(o: &mut Out, all: &[Loss]) {
    o.raw("[");
    for (i, l) in all.iter().enumerate() {
        o.raw(if i > 0 { ",{\"code\":" } else { "{\"code\":" })
            .str(l.code)
            .raw(",\"count\":")
            .int(l.count as i64)
            .raw(",\"kept\":")
            .raw(if l.kept { "true" } else { "false" })
            .raw(",\"text\":")
            .str(words(l.code))
            .raw(",\"names\":[");
        for (k, n) in l.names.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(n);
        }
        o.raw("]}");
    }
    o.raw("]");
}
