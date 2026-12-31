//! What the other files of a Flow run say of each row of its table (`flow_results`): the proposals of the search for products, the course,
//! the evidence, the known contaminants, the halogens, the suspects, the lists and the conditions. The files are joined by m/z and RT, because
//! the search for products numbers the rows again; the page shows the same words.

use mzlab_core::json::{parse, Value};

/// A file of the run: its name and its text.
pub type Named<'a> = (&'a str, &'a str);

/// The same signal in two files of the run.
pub(crate) fn same(mz: f64, rt: f64, other: &Value, rt_key: &str) -> bool {
    let at = |k: &str| other.get(k).and_then(Value::f64);
    matches!((at("mz"), at(rt_key)), (Some(m), Some(t)) if (m - mz).abs() < 2e-5 && (t - rt).abs() < 2e-3)
}

pub(crate) fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).map_or(&[][..], Value::arr)
}

/// The documents of a run, read once.
#[derive(Default)]
pub(crate) struct Docs {
    pub dig: Option<Value>,
    pub net: Option<Value>,
    frm: Option<Value>,
    bkg: Option<Value>,
    hal: Option<Value>,
    sus: Option<Value>,
    kin: Option<Value>,
    trend: Option<Value>,
    pillars: Option<Value>,
    checks: Option<Value>,
    conditions: Option<Value>,
    /// `tp-hypotheses/1`: where on the molecule the change of each product can be.
    hyp: Option<Value>,
    /// `tp-evidence/1` of each scheme step: the `structure` of each product (#8984).
    evid: Vec<Value>,
    /// `annot/1` with the regulatory lists, when the run had them.
    lists: Option<Value>,
    /// The `annot/1` the names and levels come from: the only one without lists, else the only one.
    pub annot: String,
}

impl Docs {
    pub(crate) fn read(files: &[Named]) -> Docs {
        let mut d = Docs::default();
        let mut annot: Vec<(bool, &str)> = Vec::new();
        for &(name, body) in files {
            if !name.ends_with(".json") {
                continue;
            }
            let Ok(v) = parse(body.as_bytes()) else {
                continue;
            };
            let listed = v.get("regulatory").is_some();
            match name {
                "frm.json" => d.frm = Some(v),
                "bkg.json" => d.bkg = Some(v),
                "hal.json" => d.hal = Some(v),
                "sus.json" => d.sus = Some(v),
                _ if v.get("parent_ok").is_some() => d.dig = d.dig.or(Some(v)),
                _ => match (text(&v, "schema").as_str(), text(&v, "format").as_str()) {
                    ("rete/1", _) => d.net = Some(v),
                    ("kinetic-class/1", _) => d.kin = Some(v),
                    ("trend/1", _) => d.trend = Some(v),
                    ("pillars/1", _) => d.pillars = Some(v),
                    ("plausible/1", _) => d.checks = Some(v),
                    ("conditions/1", _) => d.conditions = Some(v),
                    // the one of the first link, whose table the results show, has no prefix
                    ("tp-evidence/1", _) => d.evid.push(v),
                    ("tp-hypotheses/1", _) if d.hyp.is_none() || name == "tp-hypotheses.json" => {
                        d.hyp = Some(v)
                    }
                    (_, "annot/1") | ("annot/1", _) => {
                        annot.push((listed, body));
                        if listed {
                            d.lists = Some(v);
                        }
                    }
                    _ => {}
                },
            }
        }
        let plain: Vec<&str> = annot.iter().filter(|a| !a.0).map(|a| a.1).collect();
        let pick: Vec<&str> = if plain.is_empty() {
            annot.iter().map(|a| a.1).collect()
        } else {
            plain
        };
        if let [one] = pick.as_slice() {
            d.annot = (*one).to_string();
        }
        d
    }

    /// The row of a list that has one line per row of the table, in its order; the m/z and the RT say whether it is this table.
    fn at(doc: &Option<Value>, r: usize, mz: f64, rt: f64) -> Option<&Value> {
        let row = list(doc.as_ref()?, "rows").get(r)?;
        same(mz, rt, row, "rt_min").then_some(row)
    }

    /// The first formula that fits, from `formula.ms1`.
    pub(crate) fn formula(&self, mz: f64, rt: f64) -> String {
        let Some(frm) = &self.frm else {
            return String::new();
        };
        list(frm, "features")
            .iter()
            .find(|f| same(mz, rt, f, "rt"))
            .and_then(|f| f.get("result"))
            .and_then(|r| list(r, "candidates").first())
            .map_or(String::new(), |c| text(c, "formula"))
    }

    /// The course of a row in words and its half-life in minutes.
    pub(crate) fn course(&self, r: usize, mz: f64, rt: f64, parent: bool) -> (String, Option<f64>) {
        let kin = Self::at(&self.kin, r, mz, rt);
        let half = kin.and_then(|k| k.get("t_half_min")).and_then(Value::f64);
        let class = kin.map_or(String::new(), |k| text(k, "class"));
        let trend = || {
            let dir =
                Self::at(&self.trend, r, mz, rt).map_or(String::new(), |t| text(t, "direction"));
            match dir.as_str() {
                "rising" => "rises",
                "falling" => "falls",
                "flat" => "steady",
                _ => "",
            }
        };
        let word = match class.as_str() {
            "" | "unavailable" => trend(),
            "rising" => "rises",
            "bell" => "rises then falls",
            "decreasing" => "falls",
            _ if parent => "",
            _ => {
                let condition = kin.map_or(String::new(), |k| text(k, "condition"));
                let why: Vec<&str> = kin
                    .map_or(&[][..], |k| list(k, "by_condition"))
                    .iter()
                    .find(|c| text(c, "condition") == condition)
                    .map_or(&[][..], |c| list(c, "reasons"))
                    .iter()
                    .filter_map(Value::str)
                    .collect();
                [
                    ("blank_level", "as in the blank"),
                    ("dark_level", "as in the dark"),
                    ("below_pseudocount", "too weak"),
                    ("present_at_t0", "there from the start"),
                    ("flat", "there from the start"),
                ]
                .iter()
                .find(|(k, _)| why.contains(k))
                .map_or("unclear", |(_, w)| w)
            }
        };
        (word.to_string(), half)
    }

    /// What the MS2 of row `id` supports (`structure` of `tp-evidence/1`): the level (`answer`, `hypothesis`, `none`, or `not_computed`), the reason
    /// the detail gives or the reason it was not computed, the atoms of the parent from 1 that stay and that change, the formula a loss took away, and
    /// why nothing was placed. All empty for a row no evidence names or one written before `structure` existed, never `none` for those.
    pub(crate) fn detail(&self, id: u32) -> [String; 6] {
        let row = self.evid.iter().find_map(|d| {
            list(d, "rows")
                .iter()
                .find(|r| r.get("id").and_then(Value::f64) == Some(f64::from(id)))
        });
        let Some(s) = row
            .and_then(|r| r.get("structure"))
            .filter(|s| s.get("status").is_some())
        else {
            return Default::default();
        };
        if text(s, "status") != "computed" {
            return [
                "not_computed".into(),
                text(s, "why"),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ];
        }
        let atoms = |k: &str| {
            let set = s.get("where").map(|w| list(w, k)).unwrap_or_default();
            set.iter()
                .filter_map(Value::f64)
                .map(|a| (a as u32 + 1).to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let w = |k: &str| s.get("where").map(|w| text(w, k)).unwrap_or_default();
        let reason = s
            .get("detail")
            .map(|d| text(d, "reason"))
            .unwrap_or_default();
        [
            text(s, "level"),
            reason,
            atoms("stays"),
            atoms("changes"),
            w("lost"),
            w("skipped"),
        ]
    }

    /// What supports or speaks against the link to the molecule.
    /// The tier of the location of row `id` (`answer`, `hypothesis`, `none`), the atoms of the parent from 1 (tied first zones apart with `/`, none when
    /// no order is told) and the rules of the generation that give its formula.
    pub(crate) fn location(&self, id: u32) -> [String; 4] {
        let row = self
            .hyp
            .as_ref()
            .and_then(|d| d.get("rows")?.get(&id.to_string()));
        let Some(row) = row else {
            return Default::default();
        };
        let atoms = |z: &Value| {
            list(z, "atoms")
                .iter()
                .filter_map(Value::f64)
                .map(|a| (a as u32 + 1).to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let tier = text(row, "tier");
        let where_ = match tier.as_str() {
            "answer" => list(row, "zone")
                .iter()
                .filter_map(Value::f64)
                .map(|a| (a as u32 + 1).to_string())
                .collect::<Vec<_>>()
                .join(" "),
            "hypothesis" => list(row, "zones")
                .iter()
                .filter(|z| z.get("rank").and_then(Value::f64) == Some(1.0))
                .map(atoms)
                .collect::<Vec<_>>()
                .join(" / "),
            _ => String::new(),
        };
        let rules = list(row, "rules")
            .iter()
            .filter_map(Value::str)
            .collect::<Vec<_>>()
            .join("; ");
        let places = list(row, "rule_atoms")
            .iter()
            .map(|set| {
                set.arr()
                    .iter()
                    .filter_map(Value::f64)
                    .map(|a| (a as u32 + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join(" / ");
        [tier, where_, rules, places]
    }

    pub(crate) fn evidence(&self, id: u32) -> String {
        let Some(row) = self.pillars.as_ref().and_then(|p| {
            list(p, "rows")
                .iter()
                .find(|r| r.get("id").and_then(Value::f64) == Some(f64::from(id)))
        }) else {
            return String::new();
        };
        [("ms2", "MS2"), ("rt", "RT"), ("kinetics", "kinetics")]
            .iter()
            .filter_map(|(k, name)| {
                let sign = text(row.get(k)?, "sign");
                (!sign.is_empty() && sign != "no_data").then(|| format!("{name} {sign}"))
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The checks a row does not pass.
    pub(crate) fn checks(&self, id: u32) -> String {
        let Some(c) = &self.checks else {
            return String::new();
        };
        list(c, "checks")
            .iter()
            .filter(|c| {
                list(c, "rows")
                    .iter()
                    .any(|r| r.f64() == Some(f64::from(id)))
            })
            .map(|c| text(c, "id"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The known contaminant of a row, with the level the check gave it.
    pub(crate) fn contaminant(&self, mz: f64, rt: f64) -> String {
        let Some(b) = &self.bkg else {
            return String::new();
        };
        list(b, "rows")
            .iter()
            .find(|x| same(mz, rt, x, "rt"))
            .map_or(String::new(), |x| text(x, "bg_ion"))
    }

    /// The chlorine or bromine pattern of a row and the homologous series it is in.
    pub(crate) fn halogen(&self, mz: f64, rt: f64) -> (String, String) {
        let Some(h) = &self.hal else {
            return Default::default();
        };
        let call = list(h, "groups")
            .iter()
            .find(|x| same(mz, rt, x, "rt"))
            .map_or(String::new(), |x| text(x, "call"));
        let series = list(h, "series")
            .iter()
            .filter(|s| list(s, "members").iter().any(|m| same(mz, rt, m, "rt")))
            .map(|s| text(s, "unit"))
            .collect::<Vec<_>>()
            .join("; ");
        (call, series)
    }

    /// The names of the suspects that fit a row.
    pub(crate) fn suspects(&self, mz: f64, rt: f64) -> String {
        let Some(s) = &self.sus else {
            return String::new();
        };
        list(s, "hits")
            .iter()
            .filter(|x| same(mz, rt, x, "rt"))
            .flat_map(|h| list(h, "candidates"))
            .map(|c| text(c, "name"))
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The regulatory lists that have the compound of a row.
    pub(crate) fn lists(&self, id: u32, name: &str) -> String {
        let Some(doc) = &self.lists else {
            return String::new();
        };
        let named: Vec<&Value> = list(doc, "rows")
            .iter()
            .filter(|r| {
                !name.is_empty() && text(r, "name") == name && !list(r, "regulatory").is_empty()
            })
            .collect();
        let one = named
            .windows(2)
            .all(|w| text(w[0], "entry") == text(w[1], "entry"));
        let hit = named
            .iter()
            .find(|r| text(r, "id") == id.to_string())
            .or(named.first().filter(|_| one));
        let mut out: Vec<String> = Vec::new();
        for m in hit.map_or(&[][..], |r| list(r, "regulatory")) {
            let id = m
                .get("membership")
                .map_or(String::new(), |m| text(m, "list"));
            if !id.is_empty() && !out.contains(&id) {
                out.push(id);
            }
        }
        out.join("; ")
    }

    /// The conditions a row is found in only when treated, with their ratio to the control.
    pub(crate) fn conditions(&self, r: usize, mz: f64, rt: f64) -> String {
        let Some(doc) = &self.conditions else {
            return String::new();
        };
        let rows = list(doc, "rows");
        let is = |x: &&Value| same(mz, rt, x, "rt_min");
        let Some(row) = rows.get(r).filter(is).or_else(|| rows.iter().find(is)) else {
            return String::new();
        };
        list(row, "cells")
            .iter()
            .zip(list(doc, "conditions"))
            .filter(|(c, _)| matches!(text(c, "state").as_str(), "treated_only" | "present"))
            .map(|(_, n)| {
                let name = text(n, "name");
                if name.is_empty() {
                    "treated".to_string()
                } else {
                    name
                }
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

#[cfg(test)]
mod tests {
    use super::Docs;

    #[test]
    fn the_places_of_the_reaction_go_out_apart_from_those_of_the_spectrum() {
        const HYP: &str = r#"{"schema":"tp-hypotheses/1","rows":{"2":{"tier":"hypothesis","zones":[{"rank":1,"atoms":[4,5]}],
"rules":["n_demethylation"],"rule_atoms":[[0],[2,3]]}}}"#;
        let docs = Docs::read(&[("tp-hypotheses.json", HYP)]);
        assert_eq!(
            docs.location(2),
            ["hypothesis", "5 6", "n_demethylation", "1 / 3 4"]
        );
    }
}
