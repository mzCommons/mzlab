//! The documents of `study/1`: the sheet to fill in, the joined values as one long CSV and the audit and associations as JSON and CSV.

use super::join::Joined;
use super::link::Links;
use super::read::{find, rows};
use super::SCHEMA;
use mzlab_core::csv_safe::text_cell;
use mzlab_core::error::Result;
use mzlab_core::json::Out;

/// Columns that are not a sample, in the tables mzLab and lipid tables write.
const ABOUT: [&str; 22] = [
    "feature",
    "feature_id",
    "row_uid",
    "row_id",
    "id",
    "name",
    "mz",
    "q3",
    "rt",
    "rt_min",
    "level",
    "confidence",
    "score",
    "q_value",
    "class",
    "adduct",
    "unit",
    "result",
    "protein",
    "metabolite",
    "compound",
    "lipid",
];

/// Said with every list of pairs, on the screen and in the files: the preregistered check on an outside study failed.
const UNVALIDATED: &str = "the association step did not pass its checks on two external public studies: treat the pairs as hints to verify, not as results";

/// What the join and the associations do not do.
const LIMITS: [&str; 4] = [
    "samples are joined by the sample_id of the sheet only",
    "associations are rank correlations of two features, not causes",
    "linear removal of the factors on ranks; confounded factors cannot be separated",
    "no biological interpretation",
];

fn cell(out: &mut String, s: &str) {
    let s = text_cell(s);
    if s.contains([',', '"', '\r', '\n']) {
        out.push('"');
        out.push_str(&s.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(&s);
    }
}

fn line(out: &mut String, cells: &[&str]) {
    for (i, c) in cells.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        cell(out, c);
    }
    out.push('\n');
}

/// One line per sample column of each table, `sample_id` left for the user to fill in.
pub(super) fn template(files: &[(&str, &[u8])]) -> Result<String> {
    let mut out = String::from("layer,column,sample_id,subject_id,group,time,batch,unit\n");
    for (name, bytes) in files {
        let (head, body) = rows(bytes, name)?;
        let columns: Vec<String> = match (find(&head, "sample"), find(&head, "value")) {
            (Some(s), Some(_)) => {
                let mut seen = Vec::new();
                for r in &body {
                    let v = r.get(s).map_or("", |v| v.trim()).to_string();
                    if !v.is_empty() && !seen.contains(&v) {
                        seen.push(v);
                    }
                }
                seen
            }
            _ => head
                .iter()
                .filter(|h| !h.is_empty() && !ABOUT.iter().any(|a| h.eq_ignore_ascii_case(a)))
                .cloned()
                .collect(),
        };
        for c in columns {
            line(&mut out, &[name, &c, "", "", "", "", "", ""]);
        }
    }
    Ok(out)
}

fn each<T>(o: &mut Out, items: &[T], mut f: impl FnMut(&mut Out, &T)) {
    o.raw("[");
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        f(o, x);
    }
    o.raw("]");
}

impl Joined {
    fn audit(&self, o: &mut Out) {
        let complete = (0..self.samples.len())
            .filter(|&i| self.layers.iter().all(|l| l.has[i]))
            .count();
        o.raw("\"samples\":").int(self.samples.len() as i64);
        o.raw(",\"samples_in_every_table\":").int(complete as i64);
        o.raw(",\"sheet_sha256\":").str(&self.sheet_sha256);
        o.raw(",\"tables\":");
        each(o, &self.layers, |o, l| {
            let cells = |test: &dyn Fn(Option<f64>) -> bool| {
                l.features
                    .iter()
                    .flat_map(|f| f.values.iter().zip(&l.has))
                    .filter(|x| *x.1 && test(*x.0))
                    .count() as i64
            };
            o.raw("{\"name\":").str(&l.table.layer);
            o.raw(",\"sha256\":").str(&l.table.sha256);
            o.raw(",\"format\":")
                .str(if l.table.long { "long" } else { "wide" });
            o.raw(",\"features\":").int(l.features.len() as i64);
            o.raw(",\"samples\":")
                .int(l.has.iter().filter(|h| **h).count() as i64);
            o.raw(",\"missing\":").int(cells(&|v| v.is_none()));
            o.raw(",\"zeros\":").int(cells(&|v| v == Some(0.0)));
            o.raw(",\"unreadable\":").int(l.table.unreadable as i64);
            o.raw(",\"repeated_ids\":").int(l.table.repeated as i64);
            o.raw(",\"mixed_units\":")
                .int(l.features.iter().filter(|f| f.unit == "mixed").count() as i64);
            o.raw(",\"batches\":").int(l.batches as i64);
            o.raw(",\"batch_group_confounding\":").str(l.confounding.0);
            o.raw(",\"cramers_v\":").opt(l.confounding.1);
            o.raw(",\"columns_not_used\":").strs(&l.table.not_used);
            o.raw(",\"columns_absent\":").strs(&l.table.absent);
            o.raw("}");
        });
        let missing: Vec<usize> = (0..self.samples.len())
            .filter(|&i| !self.layers.iter().all(|l| l.has[i]))
            .collect();
        o.raw(",\"samples_missing_a_table\":");
        each(o, &missing, |o, &i| {
            let not: Vec<String> = self
                .layers
                .iter()
                .filter(|l| !l.has[i])
                .map(|l| l.table.layer.clone())
                .collect();
            o.raw("{\"sample_id\":").str(&self.samples[i].id);
            o.raw(",\"tables\":").strs(&not).raw("}");
        });
        o.raw(",\"conflicts\":");
        each(o, &self.conflicts, |o, (id, field)| {
            o.raw("{\"sample_id\":").str(id);
            o.raw(",\"field\":").str(field).raw("}");
        });
        o.raw(",\"near_ids\":");
        each(o, &self.near, |o, ids| {
            o.strs(ids);
        });
        o.raw(",\"lines_without_sample_id\":")
            .int(self.unused.len() as i64);
        o.raw(",\"tables_absent\":").strs(&self.absent_layers);
        o.raw(",\"limits\":");
        each(o, &LIMITS, |o, k| {
            o.str(k);
        });
    }

    pub fn json(&self) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":").str(SCHEMA).raw(",");
        self.audit(&mut o);
        o.raw("}\n");
        o.0
    }

    /// One line per sample, table and feature, with the batch, the unit and the confidence of each; an empty value is no value.
    pub fn csv(&self) -> String {
        let mut out = String::from(
            "sample_id,subject_id,group,time,table,batch,feature,name,value,unit,confidence,replicates\n",
        );
        for (i, s) in self.samples.iter().enumerate() {
            for (k, l) in self.layers.iter().enumerate().filter(|(_, l)| l.has[i]) {
                for f in &l.features {
                    let value = f.values[i].map(|v| format!("{v}")).unwrap_or_default();
                    for (n, c) in [
                        &s.id,
                        &s.subject,
                        &s.group,
                        &s.time,
                        &l.table.layer,
                        &s.batch[k],
                        &f.id,
                        &f.name,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if n > 0 {
                            out.push(',');
                        }
                        cell(&mut out, c);
                    }
                    out.push(',');
                    out.push_str(&value);
                    out.push(',');
                    cell(&mut out, &f.unit);
                    out.push(',');
                    cell(&mut out, &f.confidence);
                    out.push_str(&format!(",{}\n", f.replicates[i]));
                }
            }
        }
        out
    }
}

impl Links {
    fn names<'a>(&self, j: &'a Joined, at: (usize, usize)) -> [&'a str; 4] {
        let l = &j.layers[at.0];
        let f = &l.features[at.1];
        [&l.table.layer, &f.id, &f.name, &f.confidence]
    }

    pub fn json(&self, j: &Joined) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":").str(SCHEMA).raw(",");
        j.audit(&mut o);
        let adjust: Vec<String> = [
            (self.opts.adjust.batch, "batch"),
            (self.opts.adjust.group, "group"),
            (self.opts.adjust.subject, "subject"),
        ]
        .iter()
        .filter(|x| x.0)
        .map(|x| x.1.to_string())
        .collect();
        o.raw(",\"associations\":{\"external_validation\":{\"status\":\"not_passed\",\"note\":")
            .str(UNVALIDATED);
        o.raw("},\"method\":\"spearman\",\"adjusted_for\":")
            .strs(&adjust);
        o.raw(",\"alpha\":").num(self.opts.alpha);
        o.raw(",\"min_samples\":").int(self.opts.min_samples as i64);
        o.raw(",\"seed\":").int(self.opts.seed as i64);
        o.raw(",\"tests\":").int(self.tests as i64);
        o.raw(",\"not_tested\":").int(self.not_tested as i64);
        o.raw(",\"found\":").int(self.found as i64);
        o.raw(",\"shuffled_found\":");
        each(&mut o, &self.shuffled, |o, &n| {
            o.int(n as i64);
        });
        o.raw(",\"samples_a_shuffle_can_move\":")
            .int(self.movable as i64);
        o.raw(",\"listed\":");
        each(&mut o, &self.rows, |o, l| {
            let (a, b) = (self.names(j, l.a), self.names(j, l.b));
            o.raw("{\"table_a\":")
                .str(a[0])
                .raw(",\"feature_a\":")
                .str(a[1]);
            o.raw(",\"name_a\":")
                .str(a[2])
                .raw(",\"confidence_a\":")
                .str(a[3]);
            o.raw(",\"table_b\":")
                .str(b[0])
                .raw(",\"feature_b\":")
                .str(b[1]);
            o.raw(",\"name_b\":")
                .str(b[2])
                .raw(",\"confidence_b\":")
                .str(b[3]);
            o.raw(",\"n\":").int(l.n as i64);
            o.raw(",\"r\":").num(l.r);
            o.raw(",\"p\":").num(l.p);
            o.raw(",\"q\":").num(l.q).raw("}");
        });
        o.raw("}}\n");
        o.0
    }

    pub fn csv(&self, j: &Joined) -> String {
        let mut out = String::from(
            "table_a,feature_a,name_a,confidence_a,table_b,feature_b,name_b,confidence_b,n,r,p,q,external_validation\n",
        );
        for l in &self.rows {
            for c in self.names(j, l.a).into_iter().chain(self.names(j, l.b)) {
                cell(&mut out, c);
                out.push(',');
            }
            out.push_str(&format!("{},{},{},{},not_passed\n", l.n, l.r, l.p, l.q));
        }
        out
    }
}
