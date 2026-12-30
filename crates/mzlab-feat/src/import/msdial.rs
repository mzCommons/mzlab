//! MS-DIAL alignment (.txt, tab): rows about the files on top («Class», «File type», «Injection order», «Batch ID»), then the header with «Alignment ID»; the
//! MS/MS spectrum is «m/z:int m/z:int …». The files are the columns after the one that holds the word «Class»; the class averages and deviations that can
//! follow them are not files.

use super::chem::{clean_name, norm_adduct, ppm_of};
use super::delim::{cell, each_row, js_number, jstrim, num, txt, Cols};
use super::model::{Ms2, Rec, SampleInfo, Table, V};
use super::ImportError;
use std::cell::RefCell;

/// «m/z:int m/z:int …» → the two lists (a pair with a non-numeric part is skipped).
pub fn parse_spectrum(s: &str) -> Ms2 {
    let mut m = Ms2::default();
    for p in txt(s).split(char::is_whitespace) {
        let Some(k) = p.find(':').filter(|k| *k > 0) else {
            continue;
        };
        if let (Some(a), Some(b)) = (
            js_number(&p[..k]).filter(|v| v.is_finite()),
            js_number(&p[k + 1..]).filter(|v| v.is_finite()),
        ) {
            m.mz.push(a);
            m.it.push(b);
        }
    }
    m
}

struct Cx {
    ix: [Option<usize>; 14],
    samples: Vec<(String, usize)>,
    /// The scores are the 0-1 ones of MS-DIAL 5 («Simple» and «Weighted dot product»).
    unit_scores: bool,
    about: Vec<(String, SampleInfo)>,
    unread: Vec<String>,
}

const NAMES: [&[&str]; 14] = [
    &["alignment id"],
    &["average rt(min)", "average rt (min)", "average rt"],
    &["average mz", "average m/z"],
    &["metabolite name"],
    &["adduct type"],
    &["formula"],
    &["inchikey"],
    &["smiles"],
    &["dot product", "weighted dot product", "simple dot product"],
    &["reverse dot product"],
    &["total score"],
    &["ms/ms spectrum"],
    &["reference m/z"],
    &["ms/ms assigned"],
];

/// The last columns about a feature, by version: what comes after them are the files.
const LAST_META: [&str; 8] = [
    "ms/ms spectrum",
    "spectrum reference file name",
    "ms1 isotopic spectrum",
    "measured terms",
    "evidence source",
    "candidates found",
    "candidates above threshold",
    "candidates reference matched",
];

/// A column of class averages or deviations: «Average» or «Stdev» in the last row above the header, «NA» in the first one.
fn is_statistic(top: &[Vec<String>], i: usize) -> bool {
    let at = |r: Option<&Vec<String>>| txt(cell(r.map_or(&[][..], |r| r), Some(i))).to_lowercase();
    matches!(at(top.last()).as_str(), "average" | "stdev") && at(top.first()) == "na"
}

/// The columns of the header `h`; `top` are the rows above it.
fn columns(h: &[String], top: &[Vec<String>]) -> Result<Cx, ImportError> {
    let c = Cols::new(h);
    let mut ix = [None; 14];
    for (i, n) in NAMES.iter().enumerate() {
        ix[i] = c.pick(n);
    }
    if ix[0].is_none() || ix[1].is_none() || ix[2].is_none() {
        return Err(ImportError::new(
            "columns",
            "MS-DIAL table: columns Alignment ID, Average Rt and Average Mz not found",
        ));
    }
    let class = top
        .iter()
        .find_map(|r| r.iter().position(|c| txt(c).eq_ignore_ascii_case("class")));
    // a look apart: a column that only marks where the files begin is not a column that was read
    let marks = Cols::new(h);
    let start = LAST_META
        .iter()
        .filter_map(|n| marks.pick(&[n]))
        .chain(class)
        .max();
    let samples: Vec<(String, usize)> = h
        .iter()
        .enumerate()
        .filter(|(i, c)| start.is_none_or(|s| *i > s) && !c.is_empty() && !is_statistic(top, *i))
        .map(|(i, c)| (c.clone(), i))
        .collect();
    let row = |name: &str| {
        let named = |r: &&Vec<String>| r.iter().any(|c| txt(c).eq_ignore_ascii_case(name));
        top.iter().find(named)
    };
    let (class, kind, order) = (row("class"), row("file type"), row("injection order"));
    let at = |r: Option<&Vec<String>>, i| txt(cell(r.map_or(&[][..], |r| r), Some(i))).to_string();
    let about = samples.iter().map(|(name, i)| {
        let info = SampleInfo {
            class: at(class, *i),
            kind: at(kind, *i).to_lowercase(),
            order: num(&at(order, *i)),
            sample: String::new(),
        };
        (name.clone(), info)
    });
    let read: Vec<usize> = samples.iter().map(|s| s.1).collect();
    Ok(Cx {
        ix,
        about: about.collect(),
        unread: c.unread(h, &read),
        samples,
        unit_scores: c.pick(&["dot product"]).is_none() && ix[8].is_some(),
    })
}

fn annotation(x: &Cx, r: &[String], mz: f64, nm: &str) -> Rec {
    let n = |i: usize| x.ix[i].and_then(|_| num(cell(r, x.ix[i])));
    let s = |i: usize| {
        // MS-DIAL 5 writes the word null in an empty field
        Some(txt(cell(r, x.ix[i])))
            .filter(|v| !v.eq_ignore_ascii_case("null"))
            .unwrap_or("")
    };
    let mut a = Rec::default();
    for (k, v) in [
        ("source", V::s("MS-DIAL")),
        (
            "type",
            V::s(if x.unit_scores {
                "dot product (0-1)"
            } else {
                "dot product (0-1000)"
            }),
        ),
        ("score", V::opt(n(8))),
        ("reverse", V::opt(n(9))),
        ("total", V::opt(n(10))),
        ("shared", V::Null),
        ("ppm", V::opt(n(12).and_then(|r| ppm_of(mz, r)))),
        ("name", V::s(nm)),
        ("cleanName", V::Str(clean_name(nm))),
        (
            "adduct",
            V::Str(match s(4) {
                "" => String::new(),
                a => norm_adduct(a),
            }),
        ),
        ("formula", V::s(s(5))),
        ("smiles", V::s(s(7))),
        ("ik", V::s(s(6))),
        ("analog", V::Bool(false)),
        ("propagated", V::Bool(false)),
        ("external", V::Bool(true)),
        ("notes", V::List(vec![])),
    ] {
        a.set(k, v);
    }
    a
}

/// A name MS-DIAL gives without an MS2 that supports it («w/o MS2», «Low score», «No MS2»): not an annotation, and the loss report counts it.
pub(super) fn is_unproven(nm: &str) -> bool {
    let low = nm.to_lowercase();
    let marks = ["w/o ms2", "low score", "no ms2"];
    marks.iter().any(|p| low.starts_with(p))
}

/// Names that are not annotations: «Unknown», «null» and the ones without an MS2.
pub(super) fn is_placeholder(nm: &str) -> bool {
    let low = nm.to_lowercase();
    low == "null" || low.starts_with("unknown") || is_unproven(nm)
}

pub fn read_msdial(text: &str, name: &str, pol: i32) -> Result<Table, ImportError> {
    let mut t = Table::new("msdial", name, pol);
    let top: RefCell<Vec<Vec<String>>> = RefCell::default();
    let accept = |c: &[String]| {
        let header = c.iter().any(|x| jstrim(x).to_lowercase() == "alignment id");
        if !header && c.iter().any(|x| !jstrim(x).is_empty()) {
            top.borrow_mut().push(c.to_vec());
        }
        header
    };
    let head = |h: &[String]| columns(h, &top.borrow());
    let state = each_row(text, b'\t', Some(&accept), head, |x, r, _| {
        let (id, mz, rt) = (
            txt(cell(r, x.ix[0])),
            num(cell(r, x.ix[2])),
            num(cell(r, x.ix[1])),
        );
        let (Some(mz), Some(rt), false) = (mz, rt, id.is_empty()) else {
            t.left.lines += 1;
            return Ok(());
        };
        let nm = if x.ix[3].is_some() {
            txt(cell(r, x.ix[3]))
        } else {
            ""
        };
        let ann = (!nm.is_empty() && !is_placeholder(nm)).then(|| annotation(x, r, mz, nm));
        t.left.unproven += usize::from(is_unproven(nm));
        let f = t.add_feature(id, mz, rt);
        for (s, i) in &x.samples {
            if let Some(a) = num(cell(r, Some(*i))).filter(|a| *a != 0.0) {
                f.set_area(s, a);
            }
        }
        if x.ix[11].is_some() {
            let sp = parse_spectrum(cell(r, x.ix[11]));
            if !sp.mz.is_empty() {
                f.ms2 = Some(sp);
            }
        }
        f.ann.extend(ann);
        Ok(())
    })?;
    let Some(x) = state else {
        return Err(ImportError::new("columns", "MS-DIAL header not found"));
    };
    t.samples = x.samples.into_iter().map(|s| s.0).collect();
    t.about = x.about;
    t.leave(x.unread);
    t.stat("features", t.features.len() as f64);
    t.stat(
        "ms2",
        t.features.iter().filter(|f| f.ms2.is_some()).count() as f64,
    );
    Ok(t)
}
