//! `features.group@1`: groups the rows of a per-ion table that are one compound (isotopologues, adducts, multimers) without merging them: every row
//! stays, with a group id, its ion species and neutral mass when the evidence gives one, plus the edges (`ionnet/1`) that a molecular network reads.
//! Correlation from the table (`pairs`), then isotopes (`iso`) and ion identity networking (`net`); bytes in, text out for `flow run` and the `flowtab` `.wasm`.

pub mod ions;
mod iso;
mod net;
pub(crate) mod pairs;

use crate::companions::num;
use crate::store::{origin_from_meta, read_table};
use crate::table::Aligned;
use mzlab_core::budget::MemBudget;
use mzlab_core::error::Result;
use mzlab_core::json::{Out, Value};

pub use ions::Ion;

/// The parameters of the step (descriptor `steps::group`).
#[derive(Debug, Clone)]
pub struct Params {
    pub rt_tol: f64,
    pub apex_fwhm: f64,
    pub min_corr: f64,
    pub min_corr_samples: usize,
    pub ppm: f64,
    pub mz_abs: f64,
    pub max_charge: i8,
    pub ions: Vec<Ion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdgeKind {
    Ion,
    Isotope,
    Corr,
}

impl EdgeKind {
    /// The `EdgeType` of the GNPS supplementary pairs.
    pub fn gnps(self) -> &'static str {
        match self {
            EdgeKind::Ion => "MS1 annotation",
            EdgeKind::Isotope => "MS1 isotope",
            EdgeKind::Corr => "MS1 correlation",
        }
    }
}

/// An edge between rows `a < b` (row indices), with the Pearson of the heights (NaN = not tested) and its note.
#[derive(Debug, Clone)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub kind: EdgeKind,
    pub score: f64,
    pub note: String,
}

/// The result: one value per row, and the edges.
#[derive(Debug, Clone, Default)]
pub struct Grouping {
    pub group: Vec<u32>,
    pub corr_group: Vec<u32>,
    pub ion: Vec<Option<usize>>,
    pub neutral: Vec<f64>,
    pub charge: Vec<i8>,
    pub iso: Vec<u8>,
    pub edges: Vec<Edge>,
    /// Correlating pairs that got no edge because the table has more than `MOST_CORR` of them.
    pub left_out: usize,
}

/// The warning of a table with fewer files than `min_corr_samples`: no pair can be tested, so no correlation edge is written.
pub const WARN_CORR_FILES: &str = "warn.flow.group.corrFiles";

/// The warning of a table with more than `MOST_CORR` correlating pairs: the edges that only say "correlated" are left out and counted.
pub const WARN_CORR_MANY: &str = "warn.flow.group.corrMany";

/// The most correlating pairs whose edges are written (about 450 MB of text, close to the longest text a browser reads). The same on every computer.
pub const MOST_CORR: usize = 5_000_000;

/// Bytes the step holds per row (the columns of the result and of its text), per correlating pair (the pair and its sorted copy) and per
/// annotated edge (including its note, ordering and text) for the group memory estimate.
const ROW: usize = 128;
const PAIR: usize = 48;
const EDGE: usize = 200;
// Two decimal u32 IDs, a bounded correlation score, fixed keys and an empty note.
const CORR_TEXT: usize = 112;

/// The `ionnet/1` text and the warnings of the step.
#[derive(Debug, Clone)]
pub struct Grouped {
    pub text: String,
    pub warnings: Vec<&'static str>,
}

/// True when the table has enough files to test a correlation: below it every pair is untested, and an untested pair is no edge.
pub fn corr_tested(t: &Aligned, p: &Params) -> bool {
    t.n_files >= p.min_corr_samples
}

/// Groups the rows of `t` (any row count; a family-mode table is read by its reference ions).
pub fn group(t: &Aligned, p: &Params) -> Grouping {
    group_within(t, p, usize::MAX, MOST_CORR).unwrap_or_default()
}

/// `group` under a cap on the pairs held in memory, `Err(count)` past it, with the correlation edges left out past `most` pairs.
pub fn group_within(
    t: &Aligned,
    p: &Params,
    cap: usize,
    most: usize,
) -> std::result::Result<Grouping, usize> {
    let (mut g, plain) = group_parts(t, p, cap, most)?;
    g.edges.extend(plain.into_iter().map(correlation));
    sort_edges(&mut g.edges);
    Ok(g)
}

fn correlation(c: pairs::Corr) -> Edge {
    Edge {
        a: c.a,
        b: c.b,
        kind: EdgeKind::Corr,
        score: c.r,
        note: String::new(),
    }
}

fn sort_edges(edges: &mut Vec<Edge>) {
    crate::sortc::any_by(edges, |x, y| {
        x.a.cmp(&y.a).then(x.b.cmp(&y.b)).then(x.kind.cmp(&y.kind))
    });
}

// Keep the sorted plain correlations compact until a caller actually needs Edge objects.
fn group_parts(
    t: &Aligned,
    p: &Params,
    cap: usize,
    most: usize,
) -> std::result::Result<(Grouping, Vec<pairs::Corr>), usize> {
    let n = t.len();
    let (mut corr, corr_group, many) = match pairs::all(t, p, cap, most)? {
        pairs::Pairs::All(v) => {
            let g = net::components(n, v.iter().map(|c| (c.a, c.b)));
            (v, g, 0)
        }
        pairs::Pairs::Many {
            fits,
            corr_group,
            count,
        } => (fits, corr_group, count),
    };
    let (mut iso, mut charge) = (vec![0u8; n], vec![0i8; n]);
    let (iso_edges, left) = iso::isotopes(t, p, &corr, &mut iso, &mut charge);
    // a family table holds one row per envelope: its isotope rows are gone, and the charge the files read with them is in the table
    for (z, &read) in charge.iter_mut().zip(&t.meta.charge) {
        if *z == 0 {
            *z = read.saturating_abs();
        }
    }
    let (mut ion, mut neutral) = (vec![None; n], vec![f64::NAN; n]);
    let ion_edges = net::identities(t, p, &corr, &iso, &charge, &mut ion, &mut neutral);
    let group = net::components(n, iso_edges.iter().chain(&ion_edges).map(|e| (e.a, e.b)));
    let mut edges: Vec<Edge> = ion_edges.into_iter().chain(iso_edges).chain(left).collect();
    // the pairs already linked, sorted for a binary search: a scan of `edges` per pair grew as rows^4 (12 730 rows took minutes);
    // `pairs::all` gives each pair once, so plain correlations never need to join this list
    let mut linked: Vec<(usize, usize)> =
        edges.iter().map(|e| (e.a.min(e.b), e.a.max(e.b))).collect();
    crate::sortc::by(&mut linked, |x, y| x.cmp(y));
    // with fewer files than `min_corr_samples` no pair is tested: the pairs still lead the isotopes, ions and `corr_group`, but are no edge
    let tested = corr_tested(t, p);

    linked.dedup();
    let left_out = if tested {
        many.saturating_sub(linked.len())
    } else {
        0
    };
    if tested && many == 0 {
        corr.retain(|c| linked.binary_search(&(c.a, c.b)).is_err());
    } else {
        corr = Vec::new();
    }
    for e in &mut edges {
        (e.a, e.b) = (e.a.min(e.b), e.a.max(e.b));
    }
    Ok((
        Grouping {
            group,
            corr_group,
            ion,
            neutral,
            charge,
            iso,
            edges,
            left_out,
        },
        corr,
    ))
}

fn text<'a>(params: &'a [(String, Value)], k: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(n, _)| n == k)
        .and_then(|(_, v)| v.str())
}

/// The parameters of the step from the canonical parameters of the plan; `polarity` = the one of the files when the plan says `auto`.
pub fn params_of(params: &[(String, Value)], file_polarity: i8) -> Result<(Params, bool)> {
    let positive = match text(params, "polarity") {
        Some("positive") => true,
        Some("negative") => false,
        _ => file_polarity >= 0,
    };
    let list = if positive {
        text(params, "ions_pos").unwrap_or(ions::DEFAULT_POS)
    } else {
        text(params, "ions_neg").unwrap_or(ions::DEFAULT_NEG)
    };
    let p = Params {
        rt_tol: num(params, "rt_tol", 0.1),
        apex_fwhm: num(params, "apex_fwhm", 0.6),
        min_corr: num(params, "min_corr", 0.75),
        min_corr_samples: num(params, "min_corr_samples", 3.0).max(2.0) as usize,
        ppm: num(params, "ppm", 5.0),
        mz_abs: num(params, "mz_abs", 0.001),
        max_charge: num(params, "max_charge", 2.0).clamp(1.0, 3.0) as i8,
        ions: ions::parse_list(list, positive)?,
    };
    Ok((p, positive))
}

/// The `ionnet/1` text of the `.mzfeat` `table` under the parameters of the step, within `budget`: past it the refusal `error.memoryBudget`
/// (phase `group`) with the estimate of the whole step, counted without holding the pairs. Past `MOST_CORR` pairs only those with a mass relation count.
pub fn group_text(params: &[(String, Value)], table: &[u8], budget: &MemBudget) -> Result<Grouped> {
    let (t, meta) = read_table(table)?;
    let pol: i64 = origin_from_meta(&meta)
        .facts
        .iter()
        .map(|f| i64::from(f.polarity.signum()))
        .sum();
    let (p, positive) = params_of(params, pol.signum() as i8)?;
    let tested = corr_tested(&t, &p);
    let per_pair = PAIR + if tested { CORR_TEXT } else { 0 };
    let rows = t.len().saturating_mul(ROW);
    let cap = budget.left().saturating_sub(rows) / per_pair;
    let (mut g, plain) = group_parts(&t, &p, cap, MOST_CORR).map_err(|count| {
        budget.refuse("group", rows.saturating_add(count.saturating_mul(per_pair)))
    })?;
    if tested {
        let needed = rows
            .saturating_add(plain.len().saturating_mul(per_pair))
            .saturating_add(g.edges.len().saturating_mul(PAIR + EDGE));
        if needed > budget.left() {
            return Err(budget.refuse("group", needed));
        }
    }
    sort_edges(&mut g.edges);
    let mut warnings = Vec::new();
    if !tested {
        warnings.push(WARN_CORR_FILES);
    } else if g.left_out > 0 {
        warnings.push(WARN_CORR_MANY);
    }
    Ok(Grouped {
        text: report(&t, &p, positive, &g, &plain),
        warnings,
    })
}

/// `ionnet/1`: columns of one value per row (row `id` of the table), then the edges with the column names of the GNPS supplementary pairs.
pub fn to_json(t: &Aligned, p: &Params, positive: bool, g: &Grouping) -> String {
    report(t, p, positive, g, &[])
}

fn report(t: &Aligned, p: &Params, positive: bool, g: &Grouping, plain: &[pairs::Corr]) -> String {
    let n = t.len();
    let groups = g.group.iter().copied().max().unwrap_or(0);
    let mut o = Out::default();
    o.raw("{\"format\":\"ionnet/1\",\"polarity\":")
        .int(if positive { 1 } else { -1 });
    o.raw(",\"rows\":")
        .int(n as i64)
        .raw(",\"groups\":")
        .int(i64::from(groups))
        .raw(",\"ions\":[");
    for (k, i) in p.ions.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(i.name);
    }
    let ints = |o: &mut Out, key: &str, v: &mut dyn Iterator<Item = i64>| {
        o.raw(",\"").raw(key).raw("\":[");
        for (k, x) in v.enumerate() {
            o.raw(if k > 0 { "," } else { "" }).int(x);
        }
        o.raw("]");
    };
    o.raw("]");
    ints(&mut o, "id", &mut (0..n).map(|r| i64::from(t.id(r))));
    ints(&mut o, "group", &mut g.group.iter().map(|&x| i64::from(x)));
    ints(
        &mut o,
        "corr_group",
        &mut g.corr_group.iter().map(|&x| i64::from(x)),
    );
    ints(
        &mut o,
        "charge",
        &mut g.charge.iter().map(|&x| i64::from(x)),
    );
    ints(&mut o, "iso", &mut g.iso.iter().map(|&x| i64::from(x)));
    o.raw(",\"ion\":[");
    for (k, i) in g.ion.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        match i {
            Some(i) => o.str(p.ions[*i].name),
            None => o.raw("null"),
        };
    }
    o.raw("],\"neutral\":[");
    for (k, &m) in g.neutral.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        o.rounded_or_null(m, 6);
    }
    // a later step can number the rows again: the m/z and the RT still say which row is meant
    o.raw("],\"mz\":[");
    for r in 0..n {
        o.raw(if r > 0 { "," } else { "" });
        o.rounded_or_null(t.mz[r], 5);
    }
    o.raw("],\"rt\":[");
    for r in 0..n {
        o.raw(if r > 0 { "," } else { "" });
        o.rounded_or_null(t.rt[r], 3);
    }
    o.raw("]");
    if g.left_out > 0 {
        o.raw(",\"corr_left_out\":").int(g.left_out as i64);
    }
    o.raw(",\"edges\":[");
    write_edges(&mut o, t, g, plain);
    o.raw("]}");
    o.0
}

fn write_edges(o: &mut Out, t: &Aligned, g: &Grouping, plain: &[pairs::Corr]) {
    // Merge disjoint sorted runs directly into JSON, without sorting or copying plain edges.
    if !plain.is_empty() {
        let notes = g.edges.iter().map(|e| e.note.len()).sum::<usize>();
        o.0.reserve_exact((plain.len() + g.edges.len()) * CORR_TEXT + notes + 2);
    }
    let mut sep = "";
    let mut write = |e: &Edge| {
        o.raw(sep).raw("{\"ID1\":").int(i64::from(t.id(e.a)));
        o.raw(",\"ID2\":")
            .int(i64::from(t.id(e.b)))
            .raw(",\"EdgeType\":")
            .str(e.kind.gnps());
        o.raw(",\"Score\":");
        o.rounded_or_null(e.score, 4);
        o.raw(",\"Annotation\":").str(&e.note).raw("}");
        sep = ",";
    };
    let mut rest = plain.iter().copied().peekable();
    for edge in &g.edges {
        while let Some(c) = rest.next_if(|c| (c.a, c.b) < (edge.a, edge.b)) {
            write(&correlation(c));
        }
        write(edge);
    }
    for c in rest {
        write(&correlation(c));
    }
}
