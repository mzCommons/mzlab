//! One parent per group, one assessment per eligible product. No fragment drawings or full reports are built for the table.
use super::*;
use std::collections::BTreeMap;

pub(super) fn assess(
    parent: &Record,
    graph: &Mol,
    product: &Formula,
    spectra: &Spectra,
) -> (Vec<Product>, Reading, Option<Answer>, &'static str) {
    let kinds = kinds_of(&graph.formula(), product);
    let list = kinds.map_or(vec![], |k| products(parent, k));
    let reading = read(&list, graph, spectra);
    let said = answer(&list, graph, &reading.p, spectra.resolution);
    (
        list,
        reading,
        said,
        if kinds.is_none() { "change" } else { "site" },
    )
}

pub(super) fn write(
    o: &mut Out,
    list: &[Product],
    graph: &Mol,
    reading: &Reading,
    said: std::result::Result<&Answer, &str>,
    spectra: &Spectra,
    product: &Formula,
) {
    match said {
        Ok(a) => write_hypothesis(o, list, graph, reading, a, spectra.resolution, product),
        Err(why) => {
            o.raw("{\"tier\":\"none\",\"reason\":").str(why).raw("}");
        }
    }
}

/// A row's selected spectrum, with the same ownership flag as row_traces/2.
pub struct IonSpectrum<'a> {
    pub adduct: &'a str,
    pub own: bool,
    pub peaks: &'a [(f64, f64)],
}

impl<'a> IonSpectrum<'a> {
    fn usable(self, positive: bool) -> Option<&'a [(f64, f64)]> {
        let plain = if positive { "[M+H]+" } else { "[M-H]-" };
        (self.own && !self.peaks.is_empty() && (self.adduct.is_empty() || self.adduct == plain))
            .then_some(self.peaks)
    }
}

/// Builder of one tp-hypotheses/1 document. Row identifiers are local to this group.
pub struct GroupHypotheses<'a> {
    parent: Record,
    graph: Mol,
    positive: bool,
    resolution: Resolution,
    parent_ms2: &'a [(f64, f64)],
    rows: BTreeMap<u32, String>,
}

impl<'a> GroupHypotheses<'a> {
    /// A shared or incompatible parent spectrum cannot contribute evidence.
    pub fn new(
        smiles: &str,
        positive: bool,
        resolution: Resolution,
        parent_ms2: Option<IonSpectrum<'a>>,
    ) -> Result<Self> {
        let (parent, graph) = parse_parent(smiles.trim())?;
        Ok(Self {
            parent,
            graph,
            positive,
            resolution,
            parent_ms2: parent_ms2
                .and_then(|s| s.usable(positive))
                .unwrap_or_default(),
            rows: BTreeMap::new(),
        })
    }

    /// Add a product by its neutral formula. False means not assessed, distinct from an assessed tier of "none".
    pub fn add(&mut self, id: u32, formula: &str, spectrum: IonSpectrum<'_>) -> Result<bool> {
        let Some(peaks) = spectrum.usable(self.positive) else {
            return Ok(false);
        };
        if formula.trim().is_empty() {
            return Ok(false);
        }
        if self.rows.contains_key(&id) {
            return Err(bad());
        }
        let product = elements::parse_formula(formula.trim())?;
        let spectra = Spectra {
            product: peaks,
            parent: self.parent_ms2,
            positive: self.positive,
            resolution: self.resolution,
        };
        let (list, reading, said, why) = assess(&self.parent, &self.graph, &product, &spectra);
        let mut out = Out::default();
        write(
            &mut out,
            &list,
            &self.graph,
            &reading,
            said.as_ref().ok_or(why),
            &spectra,
            &product,
        );
        self.rows.insert(id, out.0);
        Ok(true)
    }

    /// The rules of the generation that give the formula of row `id`, written after its assessment and apart from it.
    fn note_rules(&mut self, id: u32, rules: &[&str]) {
        let places = reaction_places(&self.graph, rules);
        let Some(row) = self.rows.get_mut(&id) else {
            return;
        };
        if rules.is_empty() || row.pop() != Some('}') {
            return;
        }
        let mut out = Out(std::mem::take(row));
        out.raw(",\"rules\":[");
        for (i, rule) in rules.iter().enumerate() {
            out.raw(if i > 0 { "," } else { "" }).str(rule);
        }
        out.raw("]");
        if !places.is_empty() {
            out.raw(",\"rule_atoms\":[");
            for (i, set) in places.iter().enumerate() {
                out.raw(if i > 0 { "," } else { "" });
                super::atoms(&mut out, set);
            }
            out.raw("]");
        }
        out.raw("}");
        *row = out.0;
    }

    /// Numeric row order keeps output deterministic regardless of processing order.
    pub fn finish(self) -> String {
        let mut out = Out::default();
        out.raw("{\"schema\":\"tp-hypotheses/1\",\"rows\":{");
        for (i, (id, row)) in self.rows.into_iter().enumerate() {
            if i != 0 {
                out.raw(",");
            }
            out.str(&id.to_string()).raw(":").raw(&row);
        }
        out.raw("}}");
        out.0
    }
}

/// Places the reactions of a product can act on; empty when one of the ways to its formula has no place, so no place is claimed for it.
fn reaction_places(graph: &Mol, rules: &[&str]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for rule in rules {
        let sites = crate::chem::rule_sites::of_label(graph, rule);
        if sites.is_empty() {
            return Vec::new();
        }
        for set in sites {
            if !out.contains(&set) {
                out.push(set);
            }
        }
    }
    out
}

/// `tp-hypotheses/1` from a `tp-hypotheses-input/1` (`row::hypotheses::request`): the same call on the site and natively. Nothing when the parent has no
/// usable graph.
pub fn sidecar(text: &str) -> Result<Option<String>> {
    let v = json::parse(text.as_bytes()).map_err(|_| bad())?;
    let word = |x: &Value, k: &str| x.get(k).and_then(Value::str).unwrap_or("").to_string();
    let peaks = |x: Option<&Value>| -> Vec<(f64, f64)> {
        x.map_or(&[][..], Value::arr)
            .iter()
            .filter_map(|p| Some((p.arr().first()?.f64()?, p.arr().get(1)?.f64()?)))
            .collect()
    };
    if word(&v, "schema") != "tp-hypotheses-input/1" {
        return Err(bad());
    }
    let resolution = if v.get("unit").and_then(Value::bool) == Some(true) {
        Resolution::Unit
    } else {
        Resolution::High
    };
    let (adduct, parent) = (word(&v, "adduct"), peaks(v.get("parent")));
    let spectrum = IonSpectrum {
        adduct: &adduct,
        own: true,
        peaks: &parent,
    };
    let positive = v.get("positive").and_then(Value::bool) == Some(true);
    let Ok(mut group) =
        GroupHypotheses::new(&word(&v, "smiles"), positive, resolution, Some(spectrum))
    else {
        return Ok(None);
    };
    for row in v.get("rows").map_or(&[][..], Value::arr) {
        let id = row.get("id").and_then(Value::f64).ok_or_else(bad)? as u32;
        let (adduct, selected) = (word(row, "adduct"), peaks(row.get("peaks")));
        group.add(
            id,
            &word(row, "formula"),
            IonSpectrum {
                adduct: &adduct,
                own: true,
                peaks: &selected,
            },
        )?;
        let rules: Vec<&str> = row
            .get("rules")
            .map_or(&[][..], Value::arr)
            .iter()
            .filter_map(Value::str)
            .collect();
        group.note_rules(id, &rules);
    }
    Ok(Some(group.finish()))
}
