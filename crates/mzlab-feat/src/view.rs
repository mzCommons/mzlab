//! The view of a table: the rows that pass the filters and the normalisation factors of the files, with the exact parameters that made them. The
//! `.mzfeat` is never changed; the same table, samples and parameters give the same view and the same `digest`.

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use crate::aligned::{Aligned, CELL_DETECTED};
use crate::filters::{self, Rule};
use crate::filters_blank::{self, BlankOpts, Labels, Subtraction};
use crate::norm::{self, Method};
use crate::row_mobility::Mobility;
use crate::samples::Sample;
use crate::tags::Tags;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub method: Method,
    pub rules: Vec<Rule>,
    /// One factor per file (`norm::factors`).
    pub factors: Vec<f64>,
    /// Per row of the table: 0 when kept, else the 1-based rule that rejected it.
    pub why: Vec<u8>,
    /// Rows kept, in the order of `order` (ascending by default).
    pub rows: Vec<u32>,
    /// The blank subtraction of a `Rule::BlankWith` that asks for it.
    pub sub: Option<Subtraction>,
    /// The labels of the files the matched blank and replicate rules read (empty when no rule does).
    pub labels: Labels,
    /// Per file, the samples that had no blank of their batch or matrix and were compared with all blanks; `None` when no rule matches blanks.
    pub fallback: Option<Vec<bool>>,
    /// Divisor offset of the replicate SD in the QC document: 1 (sample SD, n - 1, the default) or 0 (population SD, the old behaviour).
    pub cv_ddof: usize,
    /// The `blank` object of the counts: the evidence of every row the first blank rule with options dropped; `None` without such a rule.
    pub blank_evidence: Option<String>,
    /// Names of the files without a normalisation factor (NaN); their cells are not available, never 0.
    pub unscaled: Vec<String>,
    /// The per-row factors of `Method::IstdNearest`; `factors` then holds the per-file summary.
    pub nearest: Option<crate::nearest::Nearest>,
    /// The `istd` object of the counts: per standard its row id, the rows it serves and the files without its peak.
    pub istd_evidence: Option<String>,
    /// The `istd_filled` object of the counts: the files whose standard is only gap filled; `None` when there are none.
    pub istd_filled: Option<String>,
    /// The user tags of the rows (`tags`), read by `Rule::Tag` and written by the table export; empty on most views.
    pub tags: Tags,
    /// The ion mobility and the CCS of the rows (`mobility`), written by the table export; empty on most views.
    pub mobility: Mobility,
    pub order: Order,
}

/// The order of the rows of a view; no row is ever left out by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// The order of the table.
    #[default]
    Table,
    /// The rows detected in two or more files first, then the ones detected in one; the highest first in both. A table of one file keeps its order.
    Evidence,
}

impl Order {
    /// `"table"` (also when missing) or `"evidence"`; `None` for anything else.
    pub(crate) fn from_value(v: Option<&Value>) -> Option<Order> {
        match v.map(Value::str) {
            None | Some(Some("table")) => Some(Order::Table),
            Some(Some("evidence")) => Some(Order::Evidence),
            _ => None,
        }
    }

    /// Every row of the table in this order.
    pub(crate) fn all(self, t: &Aligned) -> Vec<usize> {
        let mut rows: Vec<u32> = (0..t.len() as u32).collect();
        self.arrange(t, &mut rows);
        rows.into_iter().map(|r| r as usize).collect()
    }

    fn arrange(self, t: &Aligned, rows: &mut [u32]) {
        if self == Order::Table || t.n_files < 2 {
            return;
        }
        let key = |r: u32| {
            let found = (0..t.n_files)
                .map(|k| t.cell(r as usize, k))
                .filter(|&c| t.state[c] == CELL_DETECTED);
            let (n, top) = found.fold((0usize, 0f64), |(n, top), c| {
                (n + 1, top.max(f64::from(t.height[c])))
            });
            (n < 2, top)
        };
        let keys: std::collections::HashMap<u32, (bool, f64)> =
            rows.iter().map(|&r| (r, key(r))).collect();
        crate::sortc::by(rows, |a, b| {
            let (x, y) = (keys[a], keys[b]);
            x.0.cmp(&y.0).then(y.1.total_cmp(&x.1)).then(a.cmp(b))
        });
    }
}

/// The view of `t` under a method and a list of rules.
pub fn build(t: &Aligned, samples: &[Sample], method: &Method, rules: &[Rule]) -> Result<View> {
    build_with(t, samples, method, rules, Labels::default())
}

/// `build` with the labels of the files (batch, matrix, series, group) that the matched blank and the replicate rules read.
pub fn build_with(
    t: &Aligned,
    samples: &[Sample],
    method: &Method,
    rules: &[Rule],
    labels: Labels,
) -> Result<View> {
    build_tagged(t, samples, method, rules, (labels, Tags::default()))
}

/// `build_with` with the user tags of the rows (`Rule::Tag` reads them; the export writes them).
pub fn build_tagged(
    t: &Aligned,
    samples: &[Sample],
    method: &Method,
    rules: &[Rule],
    (labels, tags): (Labels, Tags),
) -> Result<View> {
    let nearest = match method {
        Method::IstdNearest(refs) => Some(crate::nearest::Nearest::build(t, samples, refs)?),
        Method::IstdWindows(w) => Some(crate::nearest::Nearest::from_windows(t, samples, w)?),
        _ => None,
    };
    // the blank rules compare per-file normalised areas: with a factor per row they would compare different scales
    if nearest.is_some() && rules.iter().any(|r| matches!(r, Rule::BlankWith(_, o) if o.quantity == filters_blank::Quantity::NormArea || o.subtract)) {
        return Err(crate::nearest::per_row_blank_error());
    }
    let factors = match &nearest {
        Some(n) => n.per_file(),
        None => norm::factors(t, samples, method)?,
    };
    let istd_row = match method {
        Method::Istd(r) => Some(norm::standard(t, r)?),
        _ => None,
    };
    let extra = filters::Extra {
        labels: Some(&labels),
        istd_row,
        tags: Some(&tags),
    };
    let why = filters::apply_extra(t, samples, rules, Some(&factors), &extra)?;
    let rows = (0..why.len() as u32)
        .filter(|&r| why[r as usize] == 0)
        .collect();
    let sub = filters_blank::subtraction(t, &factors, rules, (samples, &labels))?;
    let fallback = filters::blank_fallback(samples, rules, &labels);
    let unscaled = (0..t.n_files)
        .filter(|&k| {
            !factors[k].is_finite()
                || nearest
                    .as_ref()
                    .is_some_and(|n| n.per_std.iter().any(|f| !f[k].is_finite()))
        })
        .map(|k| samples[k].file.clone())
        .collect();
    let istd_evidence = match method {
        Method::IstdPropose(r) => Some(crate::norm_propose::to_json(
            t,
            samples,
            *r,
            crate::norm_propose::LIMIT,
        )),
        _ => nearest.as_ref().map(|n| n.evidence_json(t, samples)),
    };
    let stds: Vec<(usize, &[f64])> = match &nearest {
        Some(n) => n
            .std_rows
            .iter()
            .copied()
            .zip(n.per_std.iter().map(Vec::as_slice))
            .collect(),
        None => istd_row.map(|r| (r, &factors[..])).into_iter().collect(),
    };
    let istd_filled = norm::filled::to_json(t, samples, &stds);
    let blank_evidence = blank_evidence(t, samples, rules, &factors, &why, &labels)?;
    Ok(View {
        method: method.clone(),
        rules: rules.to_vec(),
        factors,
        why,
        rows,
        sub,
        labels,
        fallback,
        cv_ddof: 1,
        blank_evidence,
        unscaled,
        tags,
        mobility: Mobility::default(),
        nearest,
        istd_evidence,
        istd_filled,
        order: Order::Table,
    })
}

/// The first blank rule with the index it has in `rules`, the fold it applies and its options.
fn blank_rule(rules: &[Rule]) -> Option<(usize, f64, BlankOpts)> {
    rules.iter().enumerate().find_map(|(i, r)| match r {
        Rule::BlankWith(f, o) => Some((i, f.max(1.0), *o)),
        // The plain ratio filter is `BlankWith` with the default options, but `filters::passes` judges it with the ratio as given (it may be under 1) while
        // `BlankWith` judges with `max(1, ratio)` (`filters_blank::passes`): each rule reports the fold it applies, so the two differ on purpose under 1.
        Rule::Blank(f) => Some((i, *f, BlankOpts::default())),
        _ => None,
    })
}

/// Rows of `counts.blank.dropped` and files of its lists that are written; the totals always count all of them.
const EVIDENCE_CAP: usize = 200;

/// The evidence of the rows the first `BlankWith` rule dropped: per row its id, the deciding value, the blank level of its group and the fold (`null` when
/// no blank level above 0 exists), so the user sees why every row went; the first `EVIDENCE_CAP` rows by row order, with `dropped_total` and `truncated`.
/// It also names the automatic choices: the samples with no blank of their batch or matrix that used all blanks (`fallback_all`) and, with the subtraction,
/// the files that are neither samples nor blanks (dark) that were cut by all blanks (`ungrouped_all`). `None` when no rule is a blank rule (the plain ratio filter included: it is the default options).
fn blank_evidence(
    t: &Aligned,
    samples: &[Sample],
    rules: &[Rule],
    factors: &[f64],
    why: &[u8],
    labels: &Labels,
) -> Result<Option<String>> {
    let Some((idx, fold, o)) = blank_rule(rules) else {
        return Ok(None);
    };
    let (blank, sample) = crate::filters_nts::blank_and_samples(samples);
    let (groups, fallback) =
        filters_blank::blank_groups(o.matching, labels, &sample, &blank, t.n_files);
    let mut j = Out::default();
    j.raw("{\"quantity\":").str(match o.quantity {
        filters_blank::Quantity::Area => "area",
        filters_blank::Quantity::Height => "height",
        filters_blank::Quantity::NormArea => "norm_area",
    });
    j.raw(",\"fold\":")
        .num(fold)
        .raw(",\"groups\":")
        .int(groups.len() as i64)
        .raw(",\"dropped\":[");
    let (mut total, mut written) = (0usize, 0usize);
    for (row, &w) in why.iter().enumerate() {
        if w as usize != idx + 1 {
            continue;
        }
        total += 1;
        if written == EVIDENCE_CAP {
            continue;
        }
        j.raw(if written > 0 { "," } else { "" });
        written += 1;
        j.raw("[").int(i64::from(t.id(row)));
        match filters_blank::evidence(t, Some(factors), &o, row, &groups)? {
            Some((x, level, f)) => j.raw(",").num(x).raw(",").num(level).raw(",").num(f),
            None => j.raw(",null,0,null"),
        };
        j.raw("]");
    }
    j.raw("],\"dropped_total\":")
        .int(total as i64)
        .raw(",\"truncated\":")
        .raw(if total > written { "true" } else { "false" });
    let list = |j: &mut Out, key: &str, files: Vec<usize>| {
        j.raw(",\"")
            .raw(key)
            .raw("\":{\"total\":")
            .int(files.len() as i64)
            .raw(",\"files\":[");
        for (n, &k) in files.iter().take(EVIDENCE_CAP).enumerate() {
            j.raw(if n > 0 { "," } else { "" }).str(&samples[k].file);
        }
        j.raw("]}");
    };
    // blank files with no factor that the `norm_area` level left out (only written when there are some, so other counts keep their bytes)
    let unscaled: Vec<usize> = blank
        .iter()
        .copied()
        .filter(|&k| filters_blank::unscaled(&o, Some(factors), k))
        .collect();
    list(
        &mut j,
        "fallback_all",
        (0..t.n_files).filter(|&k| fallback[k]).collect(),
    );
    if !unscaled.is_empty() {
        list(&mut j, "unscaled_blank", unscaled);
    }
    if o.subtract {
        let used: Vec<usize> = groups.iter().flat_map(|(s, _)| s.iter().copied()).collect();
        list(
            &mut j,
            "ungrouped_all",
            (0..t.n_files)
                .filter(|&k| !blank.contains(&k) && !used.contains(&k))
                .collect(),
        );
    }
    j.raw("}");
    Ok(Some(j.0))
}

impl View {
    /// Per row of the table, the deciding fold of the first blank rule (the `blank_evidence` value, for kept rows too); `None` for a row with no blank level
    /// above 0, and `None` as a whole when no rule is a blank rule. The opt-in `blank_fold` column of the table export reads it.
    pub fn blank_folds(&self, t: &Aligned, samples: &[Sample]) -> Result<Option<Vec<Option<f64>>>> {
        let Some((_, _, o)) = blank_rule(&self.rules) else {
            return Ok(None);
        };
        let (blank, sample) = crate::filters_nts::blank_and_samples(samples);
        let (groups, _) =
            filters_blank::blank_groups(o.matching, &self.labels, &sample, &blank, t.n_files);
        let mut out = Vec::with_capacity(t.len());
        for row in 0..t.len() {
            out.push(
                filters_blank::evidence(t, Some(&self.factors), &o, row, &groups)?.map(|e| e.2),
            );
        }
        Ok(Some(out))
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Normalised area of the cell `i` of the view (row `rows[i]`) in `file`.
    pub fn area(&self, t: &Aligned, i: usize, file: usize) -> Option<f64> {
        self.area_at(t, self.rows[i] as usize, file)
    }

    /// Normalised area of row `row` of the table (not of the view) in `file`.
    pub fn area_at(&self, t: &Aligned, row: usize, file: usize) -> Option<f64> {
        let f = self
            .nearest
            .as_ref()
            .map_or(self.factors[file], |n| n.factor(row, file));
        match &self.sub {
            Some(s) => s.cell(t, f, row, file),
            None => norm::measured(t, row, file).map(|a| a * f),
        }
    }

    /// Height of row `row` of the table in `file`: the measured one, or with the height subtraction the height minus the blank.
    pub fn height_at(&self, t: &Aligned, row: usize, file: usize) -> Option<f64> {
        match &self.sub {
            Some(s) => s.height_cell(t, row, file),
            None => crate::norm::measured(t, row, file)
                .map(|_| f64::from(t.height[row * t.n_files + file])),
        }
    }

    /// The parameters of both operations: `{"normalize": ..., "filter": [...]}` (what the `.mzflow` records).
    pub fn spec_json(&self) -> String {
        let labels = if self.labels.is_empty() {
            String::new()
        } else {
            format!(",\"labels\":{}", self.labels.to_json())
        };
        // written only when it is not the default, so the digest of every existing view stays the same
        let ddof = if self.cv_ddof == 1 {
            String::new()
        } else {
            format!(",\"cv_ddof\":{}", self.cv_ddof)
        };
        let tags = if self.tags.is_empty() {
            String::new()
        } else {
            format!(",\"tags\":{}", self.tags.to_json())
        };
        let mob = if self.mobility.is_empty() {
            String::new()
        } else {
            format!(",\"mobility\":{}", self.mobility.to_json())
        };
        let order = if self.order == Order::Table {
            ""
        } else {
            ",\"order\":\"evidence\""
        };
        format!(
            "{{\"normalize\":{},\"filter\":{}{labels}{ddof}{tags}{mob}{order}}}",
            self.method.to_json(),
            filters::to_json(&self.rules)
        )
    }

    /// SHA-256 of the parameters and of the ids of the rows kept: two equal views have the same digest.
    pub fn digest(&self, t: &Aligned) -> String {
        let mut b = self.spec_json().into_bytes();
        for &r in &self.rows {
            b.extend_from_slice(&t.id(r as usize).to_le_bytes());
        }
        sha256_hex(&b)
    }

    /// Counts for the report: rows in, rows kept and, for every rule, the rows it rejected first.
    pub fn counts_json(&self) -> String {
        let mut j = Out::default();
        j.raw("{\"rows\":")
            .int(self.why.len() as i64)
            .raw(",\"kept\":")
            .int(self.rows.len() as i64)
            .raw(",\"discarded\":[");
        let mut counts = vec![0usize; self.rules.len()];
        for &w in &self.why {
            let idx = w as usize;
            if idx > 0 && idx <= counts.len() {
                counts[idx - 1] += 1;
            }
        }
        for (i, &n) in counts.iter().enumerate() {
            j.raw(if i > 0 { "," } else { "" }).int(n as i64);
        }
        j.raw("]");
        if let Some(f) = &self.fallback {
            j.raw(",\"blank_fallback\":[");
            for (i, &b) in f.iter().enumerate() {
                j.raw(if i > 0 { "," } else { "" })
                    .raw(if b { "true" } else { "false" });
            }
            j.raw("]");
        }
        if !self.unscaled.is_empty() {
            j.raw(",\"unscaled\":{\"total\":")
                .int(self.unscaled.len() as i64)
                .raw(",\"files\":[");
            for (n, f) in self.unscaled.iter().take(EVIDENCE_CAP).enumerate() {
                j.raw(if n > 0 { "," } else { "" }).str(f);
            }
            j.raw("]}");
        }
        if let Some(e) = &self.istd_evidence {
            j.raw(",\"istd\":").raw(e);
        }
        if let Some(f) = &self.istd_filled {
            j.raw(",\"istd_filled\":").raw(f);
        }
        if let Some(b) = &self.blank_evidence {
            j.raw(",\"blank\":").raw(b);
        }
        j.raw("}");
        j.0
    }
}

/// A view from the JSON of `spec_json` (both keys optional: no normalisation, no filters).
pub fn from_spec(t: &Aligned, samples: &[Sample], spec: &[u8]) -> Result<View> {
    let v = parse(spec)?;
    // a spec saved before the English keys: refuse it with a clear note instead of silently dropping its filters
    if ["normalizza", "filtra", "etichette"]
        .iter()
        .any(|k| v.get(k).is_some())
    {
        return Err(Error::new("error.viewSpecOld"));
    }
    let method = match v.get("normalize") {
        Some(m) => Method::from_json(m)?,
        None => Method::None,
    };
    let rules = v
        .get("filter")
        .map_or(Ok(Vec::new()), |f: &Value| filters::from_json(f))?;
    let labels = match v.get("labels") {
        Some(l) => Labels::from_json(l, t.n_files)?,
        None => Labels::default(),
    };
    let tags = v
        .get("tags")
        .map_or(Ok(Tags::default()), Tags::from_value)?;
    let mut view = build_tagged(t, samples, &method, &rules, (labels, tags))?;
    if let Some(d) = v.get("cv_ddof") {
        view.cv_ddof = match d.f64() {
            Some(0.0) => 0,
            Some(1.0) => 1,
            _ => return Err(norm::bad()),
        };
    }
    if let Some(m) = v.get("mobility") {
        view.mobility = Mobility::from_value(m)?;
    }
    view.order = Order::from_value(v.get("order")).ok_or_else(norm::bad)?;
    view.order.arrange(t, &mut view.rows);
    Ok(view)
}
