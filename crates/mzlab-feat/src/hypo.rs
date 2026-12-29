//! Hypotheses of the targeted pass: the ions that the chemistry says could be there, each with the label of the source that proposed it.
//! Sources: (a) the parent times the photocatalytic rules, one or two steps (`rules`, data in `TP_Mine/data/regole_tp_3.json`) and cleavages given as formulas;
//! (b) the offline suspect index; (c) the expected members of the families already found; (d) lists imported or typed by the user.
//! One pass, no loop to convergence: the order is fixed (mass, then label), so two runs give the same `Registry` byte for byte.
//! A hypothesis is a place to look, never a verdict: what it finds is graded by `target`.

pub mod biot;
pub mod chains;
mod filter;
pub mod m2obs;
mod rules;
mod sources;
pub(crate) use sources::join_dir;
mod structure;

use std::collections::BTreeMap;

use mzlab_core::elements::{self, Formula};
use mzlab_core::error::Result;
use mzlab_core::json::{round, Out};

pub use rules::{
    parse_delta, Counts, Dir, Rule, Rules, FORMAT as RULES_FORMAT, VERSION as RULES_VERSION,
};
pub(crate) use sources::from_rules;
pub use sources::{FamilyBase, GenCount, GenLog, Imported};
pub use structure::Structure;

/// Bits of `Hypothesis::sources`.
pub const SRC_RULE: u8 = 1;
pub const SRC_SUSPECT: u8 = 2;
pub const SRC_FAMILY: u8 = 4;
pub const SRC_IMPORTED: u8 = 8;
pub const SRC_CLEAVAGE: u8 = 16;
pub const SRC_NETWORK: u8 = 32;

pub const REGISTRY_FORMAT: &str = "hypotheses/3";

/// Refuses a registry of another format or version (`hypotheses/2`, with its Italian outcome names, is not converted): `error.hypo.registryFormat`.
pub fn check_registry_format(v: &mzlab_core::json::Value) -> std::result::Result<(), String> {
    match v.get("format").and_then(mzlab_core::json::Value::str) {
        Some(REGISTRY_FORMAT) => Ok(()),
        _ => Err("error.hypo.registryFormat".to_string()),
    }
}
const SRC_NAMES: [(u8, &str); 6] = [
    (SRC_RULE, "rule"),
    (SRC_SUSPECT, "suspects"),
    (SRC_FAMILY, "family"),
    (SRC_IMPORTED, "imported"),
    (SRC_CLEAVAGE, "cleavage"),
    (SRC_NETWORK, "network"),
];

#[derive(Debug, Clone)]
pub struct HypoParams {
    /// Polarity of the file to search: 1 or -1.
    pub polarity: i8,
    /// The adduct the products are searched as, one of `ADDUCTS`; None: [M+H]+ or [M-H]- by the polarity. `[M]+` or `[M]-` when the parent is an ion
    /// (`Structure::ion_params`).
    pub adduct: Option<&'static str>,
    /// Most reactions chained from the parent.
    pub max_steps: u8,
    pub min_mz: f64,
    /// Most hypotheses taken from the suspect index (the best supported first); the number cut is in the registry.
    pub max_suspects: usize,
    /// Expected members of a family in the other polarity too ([M-H]- of a positive base and the reverse).
    pub other_polarity: bool,
    /// Unit resolution: two formulas of the same nominal m/z and adduct are one hypothesis, the others are its alternatives.
    pub nominal: bool,
    /// Keep only candidates reachable from the parent in `filter_steps` steps whose M+2/M is within `m2_tol` of the reference (off by default).
    pub formula_filter: bool,
    pub filter_steps: u8,
    pub m2_tol: f64,
    /// Observed M+2/M of the parent; without it the ratio of the parent's formula.
    pub m2_ref: Option<f64>,
    /// Where `m2_ref` was read from (a `raw-isotopes/1` record, `m2obs::apply`); written in the `filter` block.
    pub m2_obs: Option<m2obs::M2Obs>,
    /// Most formulas one generation of the rules keeps (0 = no cap); the rest is counted as cut. Written with the log of the generations.
    pub max_per_generation: usize,
    /// Write the `generations` block (rules used, counts per generation) in the registry, also without a cap.
    pub generation_log: bool,
    /// Walk the rules as a network: a step may use the functional groups an earlier step of the same path made (`Rule::creates`), not only those of the
    /// parent. Needs the structure; without it, or with no rule that creates a group, the result is the flat table.
    pub rule_network: bool,
}

impl Default for HypoParams {
    fn default() -> Self {
        HypoParams {
            polarity: 1,
            adduct: None,
            max_steps: 2,
            min_mz: 50.0,
            max_suspects: 500,
            other_polarity: false,
            nominal: false,
            formula_filter: false,
            filter_steps: 2,
            m2_tol: 0.1,
            m2_ref: None,
            m2_obs: None,
            max_per_generation: 0,
            generation_log: false,
            rule_network: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hypothesis {
    pub id: u32,
    pub sources: u8,
    /// Rule ids joined by `+`, `m+1`, the adduct, the key of a suspect, the name of an imported compound.
    pub label: String,
    pub formula: String,
    pub neutral: f64,
    pub mz: f64,
    pub adduct: &'static str,
    pub polarity: i8,
    pub steps: u8,
    /// Prediction level of the weakest step (2 literature, 3 class, 4 generic); 0 without a rule.
    pub level: u8,
    pub dir: Dir,
    /// RT of the family base: the hypothesis is looked for there, not in the window of the rule.
    pub rt_ref: Option<f32>,
    /// Other ways to the same formula, with the same or more steps.
    pub alternatives: Vec<String>,
    /// Where an imported compound came from (tool, reaction, enzyme, precursor); empty otherwise and then not written in the registry.
    pub provenance: String,
    /// Structure of the product, when the list that brought the hypothesis gives one; empty for a hypothesis made from a rule, and then not written in the
    /// registry. A rule changes a formula, not a structure, so only an imported hypothesis can carry it.
    pub smiles: String,
}

/// What the search of one hypothesis gave (filled by `target`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    NotSearched,
    NotFound,
    Found(u32),
}

/// Everything the pass proves: hypotheses in a stable order, with their outcome.
#[derive(Debug, Clone)]
pub struct Registry {
    pub hyps: Vec<Hypothesis>,
    pub outcomes: Vec<Outcome>,
    pub rules_version: u32,
    pub polarity: i8,
    /// Suspect hits left out by `max_suspects`.
    pub suspects_cut: u32,
    /// Formulas of the rules left out because no molecule can have them (`sources::possible`).
    pub impossible: u32,
    /// What the formula filter did; `None` when it was off.
    pub filter: Option<filter::FilterLog>,
    /// The rules used and the counts per generation; `None` unless `generation_log` or a cap asked for it.
    pub generations: Option<GenLog>,
}

pub struct Inputs<'a> {
    pub parent: &'a str,
    pub suspects: Option<&'a crate::suspects::Suspects>,
    pub families: &'a [FamilyBase],
    pub imported: &'a [Imported],
    /// Formulas of cleavage products of the parent (the caller knows the structure; formulas alone give no fragments).
    pub fragments: &'a [String],
    /// Functional groups of the parent (`chem::graph`), when its structure is known: the rules with groups are used, the `fallback` ones are not.
    pub groups: Option<&'a [String]>,
}

pub(crate) fn to_formula(c: &Counts) -> Option<Formula> {
    let mut out = Vec::new();
    for (e, n) in c {
        if *n < 0 {
            return None;
        }
        if *n > 0 {
            out.push((e.clone(), *n as u64));
        }
    }
    Some(out)
}

pub(crate) fn counts_of(f: &Formula) -> Counts {
    // inserted one by one: `collect` into a BTreeMap brings in a sort of its own
    let mut m = Counts::new();
    for (e, n) in f {
        m.insert(e.clone(), *n as i64);
    }
    m
}

/// The adducts a product can be searched as (`HypoParams::adduct`).
pub const ADDUCTS: [&str; 5] = ["[M+H]+", "[M+Na]+", "[M+NH4]+", "[M-H]-", "[M+Cl]-"];

/// The adduct a formula is searched as and its m/z. With a parent that is an ion, a product that keeps the charge is that ion; one whose hydrogens are those of a
/// neutral molecule (the amine a quaternary ammonium loses) takes the adduct of the polarity.
pub(crate) fn ion_of_formula(f: &Formula, p: &HypoParams) -> (&'static str, f64) {
    let bare = p
        .adduct
        .is_some_and(|a| mzlab_core::adduct_table::BARE_IONS.contains(&a));
    if bare && sources::twice_dbe(f).is_some_and(|d| d % 2 != 0) {
        let a = p.adduct.unwrap_or_default();
        let m = elements::mass(f);
        return (a, elements::ion_mz(m, a).unwrap_or(m));
    }
    ion(elements::mass(f), p)
}

/// The adduct of the parameters (that of the polarity when none is set) and the m/z of a neutral mass.
pub(crate) fn ion(neutral: f64, p: &HypoParams) -> (&'static str, f64) {
    let a = p
        .adduct
        .filter(|a| !mzlab_core::adduct_table::BARE_IONS.contains(a))
        .unwrap_or(if p.polarity >= 0 { "[M+H]+" } else { "[M-H]-" });
    (a, elements::ion_mz(neutral, a).unwrap_or(neutral))
}

fn same_key(a: &Hypothesis, b: &Hypothesis) -> bool {
    same_ion(a, b, false)
}

/// Whether two hypotheses name the same ion: same formula (or, without one, the same m/z and label) and adduct, or at unit resolution the same nominal m/z.
fn same_ion(a: &Hypothesis, b: &Hypothesis, nominal: bool) -> bool {
    if nominal {
        return libm::round(a.mz) == libm::round(b.mz) && a.adduct == b.adduct;
    }
    if a.formula.is_empty() || b.formula.is_empty() {
        a.mz.to_bits() == b.mz.to_bits() && a.adduct == b.adduct && a.label == b.label
    } else {
        a.formula == b.formula && a.adduct == b.adduct
    }
}

/// Registry methods for a later round of hypotheses.
impl Registry {
    /// Adds the hypotheses of a later round: those whose ion is already in the registry are dropped, the others are sorted like `generate` does and get the
    /// next ids, so the ids and outcomes of the first round do not move. Returns how many were added.
    pub fn append(&mut self, mut extra: Vec<Hypothesis>) -> usize {
        extra.retain(|h| !self.hyps.iter().any(|x| same_key(x, h)));
        let mut order: Vec<usize> = (0..extra.len()).collect();
        crate::sortc::by(&mut order, |&a, &b| {
            let (a, b) = (&extra[a], &extra[b]);
            a.mz.total_cmp(&b.mz)
                .then_with(|| a.adduct.cmp(b.adduct))
                .then_with(|| a.formula.cmp(&b.formula))
                .then_with(|| a.label.cmp(&b.label))
        });
        let n = extra.len();
        let mut slots: Vec<Option<Hypothesis>> = extra.into_iter().map(Some).collect();
        for i in order {
            if let Some(mut h) = slots[i].take() {
                h.id = self.hyps.len() as u32;
                self.hyps.push(h);
                self.outcomes.push(Outcome::NotSearched);
            }
        }
        n
    }
}

/// Merges the hypotheses that name the same ion (same formula and adduct): sources are united, the other labels become alternatives.
fn merge(mut raw: Vec<Hypothesis>, nominal: bool) -> Vec<Hypothesis> {
    let key = |h: &Hypothesis| if nominal { libm::round(h.mz) } else { h.mz };
    crate::sortc::any_by(&mut raw, |a, b| {
        key(a)
            .total_cmp(&key(b))
            .then_with(|| a.adduct.cmp(b.adduct))
            .then_with(|| a.formula.cmp(&b.formula))
            .then_with(|| a.label.cmp(&b.label))
    });
    let mut out: Vec<Hypothesis> = Vec::with_capacity(raw.len());
    for h in raw {
        match out.last_mut() {
            Some(l) if same_ion(l, &h, nominal) => {
                l.sources |= h.sources;
                // one format for every alternative, `FORMULA (PATH)`, also when the formula is the leader's
                let other = format!("{} ({})", h.formula, h.label);
                let leader = l.formula == h.formula && l.label == h.label;
                if !leader && !l.alternatives.contains(&other) {
                    l.alternatives.push(other);
                }
                l.level = if l.level == 0 {
                    h.level
                } else if h.level == 0 {
                    l.level
                } else {
                    l.level.min(h.level)
                };
                l.rt_ref = l.rt_ref.or(h.rt_ref);
                if l.smiles.is_empty() {
                    l.smiles = h.smiles;
                }
                if l.provenance.is_empty() {
                    l.provenance = h.provenance;
                } else {
                    // whole origins compared (`precursor=1` is not in `precursor=12`); an input that already holds several (read back) adds only the new ones
                    for part in h.provenance.split(" | ").filter(|x| !x.is_empty()) {
                        if !l.provenance.split(" | ").any(|x| x == part) {
                            l.provenance = format!("{} | {part}", l.provenance);
                        }
                    }
                }
            }
            _ => out.push(h),
        }
    }
    for (i, h) in out.iter_mut().enumerate() {
        h.id = i as u32;
        crate::sortc::any_by(&mut h.alternatives, |a, b| a.cmp(b));
    }
    out
}

/// All the hypotheses of a parent, in order of m/z; ids follow that order.
pub fn generate(rules: &Rules, inp: &Inputs, p: &HypoParams) -> Result<Registry> {
    let parent = elements::parse_formula(inp.parent)?;
    let pc = counts_of(&parent);
    let (mut raw, gens) = sources::from_rules_log(rules, &pc, inp.groups, p);
    raw.extend(sources::from_fragments(inp.fragments, &pc, p)?);
    let (products, lost) = sources::from_fragment_products(rules, inp.fragments, &pc, p)?;
    raw.extend(products);
    let impossible = gens.impossible + lost;
    let mut cut = 0;
    if let Some(s) = inp.suspects {
        let (h, c) = sources::from_suspects(s, &pc, p);
        raw.extend(h);
        cut = c;
    }
    raw.extend(sources::from_families(inp.families, p));
    raw.extend(sources::from_imported(inp.imported, p)?);
    let (raw, filter) = if p.formula_filter {
        let (r, log) = filter::apply(raw, rules, &pc, inp.groups, p);
        (r, Some(log))
    } else {
        (raw, None)
    };
    let hyps = merge(raw, p.nominal);
    let outcomes = vec![Outcome::NotSearched; hyps.len()];
    Ok(Registry {
        hyps,
        outcomes,
        rules_version: rules.version,
        polarity: p.polarity,
        suspects_cut: cut,
        impossible,
        filter,
        generations: (p.generation_log || p.max_per_generation > 0 || p.rule_network)
            .then_some(gens),
    })
}

fn names(sources: u8) -> impl Iterator<Item = &'static str> {
    SRC_NAMES
        .into_iter()
        .filter(move |(b, _)| sources & b != 0)
        .map(|(_, n)| n)
}

impl Registry {
    pub fn len(&self) -> usize {
        self.hyps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hyps.is_empty()
    }

    /// Number of hypotheses of each source bit (a hypothesis with two sources counts in both).
    pub fn by_source(&self) -> BTreeMap<&'static str, u32> {
        let mut m = BTreeMap::new();
        for h in &self.hyps {
            for n in names(h.sources) {
                *m.entry(n).or_insert(0) += 1;
            }
        }
        m
    }

    pub fn found(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|o| matches!(o, Outcome::Found(_)))
            .count()
    }

    /// The registry as JSON (`hypotheses/3`): the base of the SHA-256 that compares two runs.
    pub fn to_json(&self) -> String {
        self.to_json_with("")
    }

    /// The same with the log of the imported lists (`biot::log_json`, a JSON object) as the member `imported`; empty `imported` writes none, so every registry
    /// without a list keeps its bytes.
    pub fn to_json_with(&self, imported: &str) -> String {
        let mut o = Out::default();
        o.raw("{\"format\":")
            .str(REGISTRY_FORMAT)
            .raw(",\"rules_version\":")
            .int(self.rules_version as i64);
        o.raw(",\"polarity\":")
            .int(self.polarity as i64)
            .raw(",\"tried\":")
            .int(self.len() as i64);
        o.raw(",\"found\":")
            .int(self.found() as i64)
            .raw(",\"suspects_cut\":")
            .int(self.suspects_cut as i64);
        if self.impossible > 0 {
            o.raw(",\"impossible\":").int(i64::from(self.impossible));
        }
        if let Some(f) = &self.filter {
            o.raw(",\"filter\":{\"steps\":").int(i64::from(f.steps));
            o.raw(",\"m2_tol\":").num(f.m2_tol);
            o.raw(",\"m2_ref\":").num(round(f.m2_ref, 6));
            o.raw(",\"m2_source\":").str(f.m2_source);
            if let Some(m) = &f.m2_obs {
                o.raw(",\"m2_file\":").str(&m.file).raw(",\"m2_sigma\":");
                o.opt(m.sigma.map(|s| round(s, 6)));
            }
            o.raw(",\"seen\":").int(f.seen as i64);
            o.raw(",\"kept\":").int(f.kept as i64);
            o.raw(",\"unreachable\":").int(f.unreachable as i64);
            o.raw(",\"m2_off\":").int(f.m2_off as i64);
            o.raw(",\"unchecked\":").int(f.unchecked as i64);
            o.raw(",\"structural\":").int(f.structural as i64).raw("}");
        }
        if let Some(g) = &self.generations {
            generations_json(&mut o, g);
        }
        if !imported.is_empty() {
            o.raw(",\"imported\":").raw(imported);
        }
        o.raw(",\"hypotheses\":[");
        for (i, (h, out)) in self.hyps.iter().zip(&self.outcomes).enumerate() {
            if i > 0 {
                o.raw(",");
            }
            hypothesis_json(&mut o, h, *out);
        }
        o.raw("]}");
        o.0
    }
}

/// The `generations` block: the rules the parent could use and, per generation (chained reactions), the net formulas formed and the ones the cap cut.
fn generations_json(o: &mut Out, g: &GenLog) {
    o.raw(",\"generations\":{\"profile\":").str(&g.profile);
    o.raw(",\"max_per_generation\":").int(i64::from(g.cap));
    if g.network {
        o.raw(",\"rule_network\":true");
    }
    if g.chains > 0 {
        o.raw(",\"chains\":").int(i64::from(g.chains));
        o.raw(",\"chains_cut\":").int(i64::from(g.chains_cut));
    }
    o.raw(",\"rules_skipped\":").int(i64::from(g.skipped));
    o.raw(",\"rules\":[");
    for (i, r) in g.rules.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.str(r);
    }
    o.raw("],\"counts\":[");
    for (i, c) in g.counts.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.raw("{\"generation\":").int(i64::from(c.generation));
        o.raw(",\"formed\":").int(i64::from(c.formed));
        o.raw(",\"cut\":").int(i64::from(c.cut)).raw("}");
    }
    o.raw("]}");
}

fn hypothesis_json(o: &mut Out, h: &Hypothesis, out: Outcome) {
    o.raw("{\"id\":").int(h.id as i64).raw(",\"sources\":[");
    for (i, n) in names(h.sources).enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.str(n);
    }
    o.raw("],\"label\":")
        .str(&h.label)
        .raw(",\"formula\":")
        .str(&h.formula);
    o.raw(",\"mass\":")
        .num(round(h.neutral, 6))
        .raw(",\"mz\":")
        .num(round(h.mz, 6));
    o.raw(",\"adduct\":")
        .str(h.adduct)
        .raw(",\"steps\":")
        .int(h.steps as i64)
        .raw(",\"level\":")
        .int(h.level as i64);
    o.raw(",\"rt_ref\":")
        .opt(h.rt_ref.map(f64::from))
        .raw(",\"alternatives\":[");
    for (i, a) in h.alternatives.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.str(a);
    }
    o.raw("]");
    if !h.provenance.is_empty() {
        o.raw(",\"provenance\":").str(&h.provenance);
    }
    if !h.smiles.is_empty() {
        o.raw(",\"smiles\":").str(&h.smiles);
    }
    o.raw(",\"outcome\":");
    match out {
        Outcome::NotSearched => o.str("not_searched"),
        Outcome::NotFound => o.str("not_found"),
        Outcome::Found(n) => o.raw("{\"rows\":").int(n as i64).raw("}"),
    };
    o.raw("}");
}
