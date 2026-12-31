//! `tp-structures/1`: the structures a product can have, from the parent, the change of formula and the MS2 of both, each with its probability, and what
//! the spectra allow to say (one structure, one zone, or nothing yet) with the peaks that say it. The list comes from `tp_products`, the numbers from `tp_rank`.

use crate::sortc::SortC;
use mzlab_core::elements::{self, Formula};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, round, Out, Value};
use mzlab_mol::Mol as Record;

use super::fragment_tree::MAX_ATOMS;
use super::fragments::{apply_delta, parse_delta};
use super::graph::Mol;
use super::tp_detail::{self, Detail};
use super::tp_explain::{write_explained, write_spectra};
use super::tp_hypothesis::write_hypothesis;
use super::tp_ion_evidence as ion_evidence;
use super::tp_next::{write_next, write_same_mass};
use super::tp_products::{kinds_of, products, Product};
use super::tp_rank::{answer, read, Answer, Reading, Resolution, Spectra};
use super::tp_where;

/// Structures whose pieces are told, from the most probable one.
const EXPLAINED: usize = 12;
/// Peaks shown as evidence, and the least a peak must say, in log odds.
const EVIDENCE: usize = 10;
const LEAST: f64 = 0.1;

struct Request {
    parent: Record,
    graph: Mol,
    product: Formula,
    ms2: Vec<(f64, f64)>,
    parent_ms2: Vec<(f64, f64)>,
    positive: bool,
    resolution: Resolution,
    pieces: bool,
    hypothesis: bool,
    loss_groups: bool,
    where_changed: bool,
    /// `ions` of the request: (parent m/z, kept, 0) for each ion a scan of a run holds, with no product to tie it to.
    ions: Option<Vec<(f64, bool, u32)>>,
    ion_evidence: Option<ion_evidence::Request>,
    detail: bool,
    from_change: bool,
}

fn bad() -> Error {
    Error::new("error.tpStructures.request")
}

/// `[[m/z, intensity], ...]`; a missing list is no spectrum.
fn peaks(v: Option<&Value>) -> Result<Vec<(f64, f64)>> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(vec![]);
    };
    let Value::Arr(list) = v else {
        return Err(bad());
    };
    list.iter()
        .map(|p| match p.arr() {
            [mz, i] => mz.f64().zip(i.f64()).ok_or_else(bad),
            _ => Err(bad()),
        })
        .collect()
}

#[path = "tp_group.rs"]
mod group;
pub use group::{sidecar, GroupHypotheses, IonSpectrum};

fn parse_parent(smiles: &str) -> Result<(Record, Mol)> {
    if smiles.is_empty() {
        return Err(bad());
    }
    let parent = Record::from_smiles(smiles)
        .map_err(|e| Error::new("err.mol.draw.smiles").with("message", e.to_string()))?;
    let graph = Mol::from_record(&parent, true)?;
    if graph.atoms.len() > MAX_ATOMS {
        return Err(Error::new("error.grafo.tooBig").with("max", MAX_ATOMS));
    }
    Ok((parent, graph))
}

/// `[{"ion": parent m/z, "kind": "kept"|"shifted"}, ...]` (the `ions` of a row of `raw-ms2/1`); a missing list is none.
fn read_ions(v: Option<&Value>) -> Result<Option<Vec<(f64, bool, u32)>>> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let Value::Arr(list) = v else {
        return Err(bad());
    };
    list.iter()
        .map(|x| {
            let mz = x.get("ion").and_then(Value::f64).filter(|m| *m > 0.0);
            match (mz, x.get("kind").and_then(Value::str)) {
                (Some(m), Some("kept")) => Ok((m, true, 0)),
                (Some(m), Some("shifted")) => Ok((m, false, 0)),
                _ => Err(bad()),
            }
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

/// The request (see `structures_json`). The product is given by its change («+O», «-CH2», «Cl→H») or by its formula.
fn request(text: &str) -> Result<Request> {
    let v = json::parse(text.as_bytes()).map_err(|_| bad())?;
    let word = |k: &str| match v.get(k) {
        None | Some(Value::Null) => Ok(""),
        Some(x) => x.str().map(str::trim).ok_or_else(bad),
    };
    let flag = |k: &str, default: bool| match v.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(x) => x.bool().ok_or_else(bad),
    };
    let smiles = word("smiles")?;
    let (parent, graph) = parse_parent(smiles)?;
    let ions = read_ions(v.get("ions"))?;
    let product = match (word("change")?, word("product")?) {
        // ions with no product: the zones of a run's scan, not an answer about one product (the answer is then none)
        ("", "") if ions.is_some() => graph.formula(),
        ("", "") => return Err(bad()),
        (d, "") => apply_delta(&graph.formula(), &parse_delta(d)?)?,
        ("", f) => elements::parse_formula(f)?,
        _ => return Err(bad()),
    };
    Ok(Request {
        product,
        ms2: peaks(v.get("ms2"))?,
        parent_ms2: peaks(v.get("parent_ms2"))?,
        positive: flag("positive", true)?,
        pieces: flag("pieces", false)?,
        hypothesis: flag("hypothesis", false)?,
        loss_groups: flag("loss_groups", false)?,
        detail: flag("detail", false)?,
        from_change: !word("change")?.is_empty(),
        where_changed: flag("where", false)? || ions.is_some(),
        ions,
        ion_evidence: ion_evidence::read(v.get("ion_evidence"))?,
        resolution: match word("resolution")? {
            "" | "high" => Resolution::High,
            "unit" => Resolution::Unit,
            _ => return Err(bad()),
        },
        parent,
        graph,
    })
}

/// The `loss_groups` object, from `tp_loss`; the molkit `.wasm` is built without it (the site asks the `msngrafo` `.wasm`).
#[cfg(feature = "lossgroups")]
fn loss_groups(r: &Request) -> Result<String> {
    Ok(super::tp_loss::object(
        &r.product,
        r.positive,
        r.resolution == Resolution::Unit,
        &r.ms2,
    ))
}

#[cfg(not(feature = "lossgroups"))]
fn loss_groups(_: &Request) -> Result<String> {
    Err(bad())
}

/// The `where` object: the atoms of the parent in fragments the product still holds or holds moved, from the strong ions of the parent MS2.
fn where_changed(o: &mut Out, r: &Request) {
    let parent = r.graph.formula();
    let delta = elements::mass(&r.product) - elements::mass(&parent);
    let blank = ion_evidence::Request::blank();
    let asked = r.ion_evidence.as_ref().unwrap_or(&blank);
    let why = if r.resolution == Resolution::Unit {
        Some("unit_resolution")
    } else if r.parent_ms2.is_empty() {
        Some("no_parent_ms2")
    } else if r.ms2.is_empty() {
        Some("no_product_ms2")
    } else {
        None
    };
    if let Some(ions) = &r.ions {
        o.raw(",\"where\":{");
        tp_where::write_seen(o, &r.graph, ions, &parent, &r.product, r.positive);
        return;
    }
    let seen = ion_evidence::outcomes(
        asked,
        &r.parent_ms2,
        &r.ms2,
        delta,
        r.positive,
        r.resolution,
    );
    tp_where::write(o, &r.graph, &seen, &parent, &r.product, why, r.positive);
}

/// `tp-structures/1` of a request `{"smiles", "change"|"product", "ms2", "parent_ms2", "positive", "resolution": "high"|"unit", "pieces", "hypothesis", "loss_groups", "where"}`; only the SMILES and the
/// change are needed. `answer` is `structure`, `zone`, `open` (the spectra do not decide) or `none` (`reason`: `change`, not one this module writes, or
/// `site`, no place for it in this parent). `structures` go from the most to the least probable; `kept` marks those that hold 95% of the probability, the
/// others are excluded. Atoms are 0-based positions in the SMILES of the parent. `evidence` lists the peaks that speak most for or against what is said,
/// or for the structures kept when nothing is. `next` names what could separate the structures kept, `same_mass` the other changes of the same nominal mass
/// at unit resolution; both come from `tp_next`. With `pieces`, `spectra` lists the peaks used and each structure kept (the first `EXPLAINED`) says in
/// `change` which of its atoms the change touched, in `unexplained` the share of the product's signal no piece explains and in `explains`, peak by peak, the piece it comes from and what the peak says for it against the average of the others.
pub fn structures_json(text: &str) -> Result<String> {
    let r = request(text)?;
    let spectra = Spectra {
        product: &r.ms2,
        parent: &r.parent_ms2,
        positive: r.positive,
        resolution: r.resolution,
    };
    let (list, reading, said, why) = group::assess(&r.parent, &r.graph, &r.product, &spectra);
    let sign = if r.positive { 1.0 } else { -1.0 };
    let mut o = Out::default();
    o.raw("{\"schema\":\"tp-structures/1\",\"product\":{\"formula\":")
        .str(&elements::fmt(&r.product))
        .raw(",\"mz\":")
        .num(round(
            elements::mass(&r.product) + sign * elements::PROTON,
            4,
        ))
        .raw("},\"positive\":")
        .raw(if r.positive { "true" } else { "false" })
        .raw(",\"resolution\":")
        .str(match r.resolution {
            Resolution::High => "high",
            Resolution::Unit => "unit",
        })
        .raw(",\"peaks\":{\"product\":")
        .int(reading.own as i64)
        .raw(",\"parent\":")
        .int((reading.peaks.len() - reading.own) as i64)
        .raw("},\"answer\":");
    match &said {
        Some(a) => {
            let place = found(&mut o, &list, &reading, a, r.pieces.then_some(&spectra));
            let mass = elements::mass(&r.product);
            write_next(&mut o, &list, &reading, a, &spectra, mass, &place);
        }
        None => {
            o.str("none")
                .raw(",\"reason\":")
                .str(why)
                .raw(",\"structures\":[],\"evidence\":[],\"next\":[]");
        }
    }
    write_same_mass(&mut o, &r.parent, &r.graph, &r.product, &spectra);
    if r.hypothesis {
        o.raw(",\"hypothesis\":");
        group::write(
            &mut o,
            &list,
            &r.graph,
            &reading,
            said.as_ref().ok_or(why),
            &spectra,
            &r.product,
        );
    }
    let delta = elements::mass(&r.product) - elements::mass(&r.graph.formula());
    if r.detail {
        let d = Detail {
            list: &list,
            graph: &r.graph,
            reading: &reading,
            said: said.as_ref().ok_or(why),
            spectra: &spectra,
            product: &r.product,
            from_change: r.from_change,
        };
        tp_detail::write(&mut o, &d, delta);
    }
    write_ion_evidence(&mut o, &r, delta);
    if r.where_changed {
        where_changed(&mut o, &r);
    }
    if r.loss_groups {
        o.raw(",\"loss_groups\":").raw(&loss_groups(&r)?);
    }
    o.raw("}");
    Ok(o.0)
}

/// The `ion_evidence` object, when asked for: `delta` is the change of mass the ions are looked for with.
fn write_ion_evidence(o: &mut Out, r: &Request, delta: f64) {
    if let Some(e) = &r.ion_evidence {
        ion_evidence::write(o, e, &r.parent_ms2, &r.ms2, delta, r.positive, r.resolution);
    }
}

pub(super) fn atoms(o: &mut Out, list: &[usize]) {
    for (i, a) in list.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "[" }).int(*a as i64);
    }
    o.raw(if list.is_empty() { "[]" } else { "]" });
}

/// The answer with its structures and evidence, and their pieces when `spectra` is given; gives back where each structure of `list` stands in the answer.
fn found(
    o: &mut Out,
    list: &[Product],
    r: &Reading,
    a: &Answer,
    spectra: Option<&Spectra>,
) -> Vec<usize> {
    o.str(a.says).raw(",\"zone\":{\"atoms\":");
    atoms(o, &a.zone);
    o.raw(",\"probability\":")
        .num(round(a.zone_probability, 4))
        .raw(",\"of\":")
        .int(a.zones as i64)
        .raw("},\"structures\":[");
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sortc_by(|x, y| r.p[*y].total_cmp(&r.p[*x]).then(x.cmp(y)));
    for (n, &i) in order.iter().enumerate() {
        let x = &list[i];
        o.raw(if n > 0 {
            ",{\"smiles\":"
        } else {
            "{\"smiles\":"
        })
        .str(&x.smiles)
        .raw(",\"kinds\":[");
        for (k, kind) in x.kinds.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(kind);
        }
        o.raw("],\"atoms\":");
        atoms(o, &x.atoms);
        o.raw(",\"probability\":")
            .num(round(r.p[i], 4))
            .raw(",\"kept\":")
            .raw(if a.kept[i] { "true" } else { "false" })
            .raw(",\"unstable\":")
            .raw(if x.unstable { "true" } else { "false" });
        if let Some(s) = spectra.filter(|_| n < EXPLAINED && a.kept[i]) {
            write_explained(o, list, r, s, i);
        }
        o.raw("}");
    }
    o.raw("],\"evidence\":[");
    // what is said against the rest: the structure, its zone, or the structures kept while nothing is decided
    let group: Vec<bool> = match a.says {
        "structure" => (0..list.len()).map(|i| i == a.best).collect(),
        "zone" => a.in_zone.clone(),
        _ => a.kept.clone(),
    };
    let says = r.speaks_for(&group);
    let mut top: Vec<usize> = (0..says.len())
        .filter(|k| says[*k].abs() >= LEAST)
        .collect();
    top.sortc_by(|x, y| says[*y].abs().total_cmp(&says[*x].abs()).then(x.cmp(y)));
    for (n, &k) in top.iter().take(EVIDENCE).enumerate() {
        o.raw(if n > 0 { ",{\"of\":" } else { "{\"of\":" })
            .str(if k < r.own { "product" } else { "parent" })
            .raw(",\"mz\":")
            .num(round(r.peaks[k].0, 4))
            .raw(",\"height\":")
            .num(round(r.peaks[k].1 * 100.0, 1))
            .raw(",\"log_odds\":")
            .num(round(says[k], 2))
            .raw("}");
    }
    o.raw("]");
    if spectra.is_some() {
        write_spectra(o, r);
    }
    let mut place = vec![0; list.len()];
    for (n, &i) in order.iter().enumerate() {
        place[i] = n;
    }
    place
}

#[cfg(test)]
#[path = "tp_structures_tests.rs"]
mod tests;
