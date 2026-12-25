//! `tp.scheme@1`: the transformation scheme of a run as a table of its arcs (CSV) and a figure (SVG). The products are the rows `tp.link` calls products; an arc
//! comes from the change the interpretation gives a row (from the parent, or from the row the network ties it to) and, with the `rete/1` of `tp.network`, from the
//! network. Of the arcs that reach a product one is its main arc (`flow_scheme_tree`): it gives the column of the product and is the one the figure labels.
//! Bytes in, two texts out: `flow run` and the `.wasm` `flowscheme` write the same bytes.

use std::collections::HashMap;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};

use crate::flow_compare::param;
use crate::flow_scheme_react::Reactions;
use crate::flow_scheme_tree::place;
use crate::hypo::{Counts, Rules};
use crate::interp_read::Rows;
use crate::netarcs::{counts, delta_label, neutral_mass};
use crate::product_names::{product_names, Named};
use crate::sortc::SortC;
use crate::store::{read_table, Slice};
use crate::table::Aligned;
use crate::tp::{NO_PARENT, ST_TP};

pub const COLUMNS: &str = "from,to,from_row,to_row,reaction,delta_formula,delta_mass,delta_mass_observed,delta_rt_min,source,rule_origin,generation,kinetics,ms2_equal,ms2_shifted,level,main";

/// A box of the scheme: the parent (always the first) or a product.
#[derive(Debug, Default)]
pub struct Product {
    pub id: u32,
    pub name: String,
    pub mz: f64,
    pub rt: f64,
    /// Neutral formula, empty when the run proposes none.
    pub formula: String,
    pub level: String,
    /// Reactions away from the parent along the main arcs; `None` when no arc leads to it.
    pub generation: Option<u32>,
}

/// An arc between two boxes (indexes of the products).
#[derive(Debug, Default)]
pub struct Arc {
    pub from: usize,
    pub to: usize,
    /// The reactions of the rules that give this change of formula, the likeliest first; empty when no rule does.
    pub reactions: Vec<String>,
    /// Reactions in a row it stands for (2 when only a pair of rules gives the change).
    pub steps: u32,
    pub delta: String,
    pub delta_mass: f64,
    /// Origin of the change in the interpretation (`rule`, `cleavage`, `imported`, `formula`); empty when only the network has the arc.
    pub source: String,
    pub in_network: bool,
    /// `literature`, `class` or `generic`: the origin of the first rule.
    pub scope: String,
    /// `consistent`, `against` or `n/a`, from the network.
    pub kinetic: String,
    pub ms2: Option<(u32, u32)>,
    pub main: bool,
}

pub struct Scheme {
    pub products: Vec<Product>,
    pub arcs: Vec<Arc>,
}

/// The two files of the step.
pub struct Made {
    pub csv: String,
    pub svg: String,
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or_default()
}

fn whole(v: &Value, k: &str) -> Option<u32> {
    v.get(k).and_then(Value::f64).map(|x| x as u32)
}

/// The formula of the parent: the ion of the parent changed as one product goes from its ion to its neutral, so the polarity is the one of the run.
fn parent_formula(ion: &str, rows: &[(usize, Option<Value>)]) -> String {
    let p = counts(ion);
    let shift = rows.iter().filter_map(|(_, c)| c.as_ref()).find_map(|c| {
        let (n, i) = (
            counts(text(c, "neutral_formula")),
            counts(text(c, "ion_formula")),
        );
        (c.get("on").is_none() && !n.is_empty() && !i.is_empty()).then_some((n, i))
    });
    let Some((neutral, own)) = shift else {
        return String::new();
    };
    let get = |c: &Counts, e: &str| c.get(e).copied().unwrap_or(0);
    let f: Vec<(String, u64)> = p
        .keys()
        .chain(neutral.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|e| (e.clone(), get(&p, e) + get(&neutral, e) - get(&own, e)))
        .filter(|(_, n)| *n > 0)
        .map(|(e, n)| (e, n as u64))
        .collect();
    mzlab_core::elements::fmt(&f)
}

/// The change of formula of an arc: its words, its mass and the reactions that give it. `first` is the rule the network names.
fn explain(a: &mut Arc, p: &[Product], react: &Reactions, first: &str) {
    let (f, t) = (counts(&p[a.from].formula), counts(&p[a.to].formula));
    a.steps = 1;
    if f.is_empty() || t.is_empty() {
        return;
    }
    a.delta = delta_label(&f, &t);
    a.delta_mass = neutral_mass(&t) - neutral_mass(&f);
    let r = react.of(&f, &t, first, a.from == 0);
    a.reactions = r.names;
    a.steps = r.steps;
    a.scope = r.scope.to_string();
}

/// The arcs of a `rete/1`, joined to the ones already read.
fn add_network(
    arcs: &mut Vec<Arc>,
    products: &[Product],
    at: &HashMap<u32, usize>,
    react: &Reactions,
    rete: &[u8],
) -> Result<()> {
    let bad = || {
        Error::new("err.compare.input")
            .with("detail", "network: not a rete/1 document (tp.network)")
    };
    let v = json::parse(rete).map_err(|_| bad())?;
    if text(&v, "schema") != "rete/1" {
        return Err(bad());
    }
    let mut have: HashMap<(usize, usize), usize> = arcs
        .iter()
        .enumerate()
        .map(|(i, a)| ((a.from, a.to), i))
        .collect();
    for n in v.get("arcs").map_or(&[][..], Value::arr) {
        let end = |k: &str| whole(n, k).and_then(|id| at.get(&id).copied());
        let (Some(from), Some(to)) = (end("from"), end("to")) else {
            continue;
        };
        let k = *have.entry((from, to)).or_insert_with(|| {
            arcs.push(Arc {
                from,
                to,
                ..Arc::default()
            });
            arcs.len() - 1
        });
        let a = &mut arcs[k];
        a.in_network = true;
        explain(a, products, react, text(n, "rule"));
        a.scope = text(n, "scope").to_string();
        a.kinetic = text(n, "kinetic").to_string();
        a.ms2 = n
            .get("ms2")
            .and_then(|m| Some((whole(m, "n_equal")?, whole(m, "n_shifted")?)));
    }
    Ok(())
}

/// The rows `tp.link` calls products, each with the change the interpretation gives it.
fn changes(tp: &[u8], interp: &Rows, t: &Aligned) -> Result<Vec<(usize, Option<Value>)>> {
    let mut rows = Vec::new();
    for r in (0..t.len())
        .filter(|&r| r != t.tp.parent_row as usize && t.tp.status.get(r) == Some(&ST_TP))
    {
        let v = interp
            .text(&mut Slice(tp), tp.len() as u64, t.id(r))?
            .map(|s| json::parse(s.as_bytes()))
            .transpose()?;
        // a row the interpretation hid (its mass error) is not a product of the run
        if v.as_ref().is_some_and(|v| !text(v, "hidden").is_empty()) {
            continue;
        }
        let change = v.and_then(|v| v.get("change").filter(|c| !c.is_null()).cloned());
        rows.push((r, change));
    }
    Ok(rows)
}

/// The arcs of the interpretation: each product from the parent, or from the row the network tied it to.
fn own_arcs(
    rows: &[(usize, Option<Value>)],
    products: &[Product],
    at: &HashMap<u32, usize>,
    react: &Reactions,
) -> Vec<Arc> {
    let mut arcs = Vec::new();
    for (k, (_, change)) in rows.iter().enumerate() {
        let Some(c) = change else { continue };
        let by_network = text(c, "source") == "network";
        let from = match whole(c, "from").filter(|_| by_network) {
            Some(id) => at.get(&id).copied(),
            None => Some(0),
        };
        let Some(from) = from else { continue };
        let mut a = Arc {
            from,
            to: k + 1,
            in_network: by_network,
            source: if by_network { "" } else { text(c, "source") }.to_string(),
            ..Arc::default()
        };
        explain(&mut a, products, react, text(c, "rule"));
        arcs.push(a);
    }
    arcs
}

/// The names of the products, by mass and order of elution (`product_names`); the parent keeps its own.
fn name_products(products: &mut [Product]) {
    let named: Vec<Named> = products[1..]
        .iter()
        .map(|p| Named {
            id: i64::from(p.id),
            mz: p.mz,
            formula: &p.formula,
            rt: Some(p.rt),
        })
        .collect();
    for (p, n) in product_names(&named).into_iter().enumerate() {
        products[p + 1].name = n;
    }
}

/// The functional groups of a structure of the parent (`grafo/1`, the text `parent::parent_of` and the page build from its SMILES).
fn groups_of(structure: &[u8]) -> Result<Vec<String>> {
    let v = json::parse(structure).map_err(|_| {
        Error::new("err.compare.input").with("detail", "parent: not a structure (grafo/1)")
    })?;
    Ok(v.get("groups")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter_map(|g| g.str().map(str::to_string))
        .collect())
}

/// The products and the arcs of `tp` (a `.mzfeat` written by `tp.link`), with the `rete/1` of `tp.network` and the `annot/1` levels when given.
pub fn scheme(
    tp: &[u8],
    network: Option<&[u8]>,
    levels: Option<&[u8]>,
    rules: &[u8],
    structure: Option<&[u8]>,
) -> Result<Scheme> {
    let (t, _) = read_table(tp)?;
    if t.tp.is_empty() || t.tp.parent_row == NO_PARENT {
        return Err(Error::new("error.tpNoBlock"));
    }
    let interp = Rows::open(&mut Slice(tp), tp.len() as u64)?
        .ok_or_else(|| Error::new("error.rete.noInterp"))?;
    let rules = Rules::parse(rules)?;
    let react = Reactions::new(&rules, structure.map(groups_of).transpose()?);
    let levels: HashMap<String, String> = levels
        .map(crate::flow_trend::levels_of)
        .transpose()?
        .unwrap_or_default()
        .into_iter()
        .collect();
    let level = |id: u32| levels.get(&id.to_string()).cloned().unwrap_or_default();

    let pr = t.tp.parent_row as usize;
    let rows = changes(tp, &interp, &t)?;
    let ion = interp
        .meta()
        .get("parent")
        .map_or("", |p| text(p, "ion_formula"));
    let mut products = vec![Product {
        id: t.id(pr),
        name: "Parent".into(),
        mz: t.tp.parent_ion_mz(&t),
        rt: t.rt[pr],
        formula: parent_formula(ion, &rows),
        level: level(t.id(pr)),
        generation: Some(0),
    }];
    products.extend(rows.iter().map(|(r, c)| {
        Product {
            id: t.id(*r),
            mz: t.mz[*r],
            rt: t.rt[*r],
            formula: c
                .as_ref()
                .map_or("", |c| text(c, "neutral_formula"))
                .to_string(),
            level: level(t.id(*r)),
            ..Product::default()
        }
    }));
    name_products(&mut products);
    let at: HashMap<u32, usize> = products
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id, i))
        .collect();

    let mut arcs = own_arcs(&rows, &products, &at, &react);
    if let Some(n) = network {
        add_network(&mut arcs, &products, &at, &react, n)?;
    }
    place(&mut products, &mut arcs);
    arcs.sortc_by_key(|a| (products[a.to].generation, a.to, !a.main, a.from));
    Ok(Scheme { products, arcs })
}

fn quoted(s: &str) -> String {
    let s = &*mzlab_core::csv_safe::safe_cell(s);
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn num(v: f64, d: usize) -> String {
    let s = format!("{v:.d$}");
    // a difference that rounds to nothing has no sign
    match s.strip_prefix('-') {
        Some(z) if z.bytes().all(|b| b == b'0' || b == b'.') => z.to_string(),
        _ => s,
    }
}

/// One line per arc, by generation and product, the main arc first; then one line per product no arc leads to, with no source.
pub fn csv(s: &Scheme) -> String {
    let mut out = String::from(COLUMNS);
    out.push('\n');
    let opt = |v: Option<u32>| v.map_or(String::new(), |n| n.to_string());
    let mut line = |cells: &[String]| {
        out.push_str(
            &cells
                .iter()
                .map(|c| quoted(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    };
    for a in &s.arcs {
        let (f, t) = (&s.products[a.from], &s.products[a.to]);
        let source = match (a.source.is_empty(), a.in_network) {
            (false, true) => format!("{}+network", a.source),
            (false, false) => a.source.clone(),
            _ => "network".to_string(),
        };
        line(&[
            f.name.clone(),
            t.name.clone(),
            f.id.to_string(),
            t.id.to_string(),
            a.reactions.join(" | "),
            a.delta.clone(),
            if a.delta.is_empty() {
                String::new()
            } else {
                num(a.delta_mass, 5)
            },
            num(t.mz - f.mz, 5),
            num(t.rt - f.rt, 3),
            source,
            a.scope.clone(),
            opt(t.generation),
            a.kinetic.clone(),
            opt(a.ms2.map(|m| m.0)),
            opt(a.ms2.map(|m| m.1)),
            t.level.clone(),
            if a.main { "yes" } else { "no" }.to_string(),
        ]);
    }
    for p in s.products.iter().filter(|p| p.generation.is_none()) {
        let mut cells = vec![String::new(); COLUMNS.split(',').count()];
        cells[1] = p.name.clone();
        cells[3] = p.id.to_string();
        cells[15] = p.level.clone();
        line(&cells);
    }
    out
}

/// The CSV and the SVG of the step under `params` (`arcs`: `main` draws one arc per product, `all` every arc).
pub fn scheme_texts(
    params: &[(String, Value)],
    tp: &[u8],
    network: Option<&[u8]>,
    levels: Option<&[u8]>,
    rules: &[u8],
    structure: Option<&[u8]>,
) -> Result<Made> {
    let all = match param(params, "arcs").and_then(Value::str).unwrap_or("main") {
        "main" => false,
        "all" => true,
        _ => {
            return Err(Error::new("err.compare.param").with("detail", "arcs must be main or all"));
        }
    };
    let s = scheme(tp, network, levels, rules, structure)?;
    Ok(Made {
        csv: csv(&s),
        svg: crate::flow_scheme_svg::svg(&s, all),
    })
}
