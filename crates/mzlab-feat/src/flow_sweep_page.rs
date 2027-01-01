//! `flow sweep` for the Flow page: the trials run there one at a time, so each table becomes the JSON of its points as soon as it is made, and the document
//! and the tables of the comparison are written at the end from those and from the `flowbatch/1` of each trial. The bytes are those of the command.

use mzlab_core::flow::sweep::{trials, vary};
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::{Error, Result};

use super::{Done, Group, Near, Point, Sweep, Written};

/// The points of a table, one list for each: m/z, m/z of the fragment, RT, area, MS2, name, role, formula.
pub fn points_json(points: &[Point]) -> String {
    let mut o = Out::default();
    o.raw("[");
    for (k, p) in points.iter().enumerate() {
        o.raw(if k > 0 { ",[" } else { "[" }).num(p.mz).raw(",");
        o.num(p.q3.unwrap_or(f64::NAN)).raw(",").num(p.rt).raw(",");
        o.num(p.area.unwrap_or(f64::NAN));
        o.raw(if p.ms2 { ",true," } else { ",false," });
        o.str(&p.name).raw(",").str(&p.role).raw(",");
        o.str(&p.formula);
        if p.q3.is_some() && p.polarity != 0 {
            o.raw(",").num(f64::from(p.polarity));
        }
        o.raw("]");
    }
    o.raw("]");
    o.0
}

fn point(v: &Value) -> Option<Point> {
    let [mz, q3, rt, area, ms2, name, role, formula, rest @ ..] = v.arr() else {
        return None;
    };
    let word = |v: &Value| v.str().map(String::from);
    Some(Point {
        mz: mz.f64()?,
        q3: q3.f64(),
        polarity: match rest {
            [] => 0,
            [sign] if sign.f64()? == 1.0 => 1,
            [sign] if sign.f64()? == -1.0 => -1,
            _ => return None,
        },
        rt: rt.f64()?,
        area: area.f64(),
        ms2: ms2.bool()?,
        name: word(name)?,
        role: word(role)?,
        formula: word(formula)?,
    })
}

/// The whole sweep: `{"vary":["det.min_height=1,2"],"one_at_a_time","max","match":{"ppm","da","rt_min"}?,"steps":[total,different],
/// "units":{"g1":true},"trials":[{"doc":<flowbatch/1>,"tables":{"g1":<points>}}]}`, the trials in the order of `trials`.
pub fn from_page(text: &str) -> Result<Written> {
    let q = parse(text.as_bytes())?;
    let bad = |why: &str| Error::new("err.cli.usage").with("message", why);
    let list = |k: &str| q.get(k).map_or(&[][..], Value::arr);
    let count = |v: Option<&Value>| v.and_then(Value::f64).unwrap_or(0.0) as usize;
    let on = |k: &str| q.get(k).and_then(Value::bool) == Some(true);
    let values = list("vary").iter().filter_map(Value::str).map(vary);
    let values = values
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| bad(&e))?;
    let all = trials(&values, on("one_at_a_time"), count(q.get("max"))).map_err(|e| bad(&e))?;
    let runs = list("trials");
    let docs: Vec<&Value> = runs.iter().filter_map(|r| r.get("doc")).collect();
    if docs.len() != all.len() || docs.is_empty() {
        return Err(bad("one document for each trial"));
    }
    let near = |k: &str, or: f64| {
        let v = q.get("match").and_then(|m| m.get(k)).and_then(Value::f64);
        v.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(or)
    };
    let or = Near::default();
    let near = Near {
        ppm: near("ppm", or.ppm),
        da: near("da", or.da),
        rt: near("rt_min", or.rt),
    };
    let groups_of = |d: &Value| d.get("groups").map_or(Vec::new(), |g| g.arr().to_vec());
    let word = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    let group = |first: &Value| {
        let id = word(first, "group");
        let (mut done, mut tables) = (Vec::new(), Vec::new());
        for r in runs {
            let doc = r.get("doc").map(groups_of).unwrap_or_default();
            let mine = doc.iter().find(|g| word(g, "group") == id);
            let mut d = Done {
                state: mine.map_or(String::new(), |g| word(g, "state")),
                error_key: mine
                    .and_then(|g| g.get("problem"))
                    .map_or(String::new(), |p| word(p, "error_key")),
            };
            let table = r.get("tables").and_then(|t| t.get(&id));
            // a table that could not be read has the key of its error in its place
            if let Some(key) = table.and_then(Value::str) {
                d.error_key = key.into();
            }
            let points = table.filter(|t| matches!(t, Value::Arr(_)));
            tables.push(match points {
                Some(t) => {
                    let all: Option<Vec<Point>> = t.arr().iter().map(point).collect();
                    Some(all.ok_or_else(|| bad("a table is not a list of points"))?)
                }
                None => None,
            });
            done.push(d);
        }
        let unit = q.get("units").and_then(|u| u.get(&id));
        Ok(Group {
            files: first.get("files").map_or(0, |f| f.arr().len()),
            unit: unit.and_then(Value::bool) == Some(true),
            id,
            done,
            tables,
        })
    };
    let groups: Vec<Group> = groups_of(docs[0])
        .iter()
        .map(group)
        .collect::<Result<_>>()?;
    let codes: Vec<u8> = docs.iter().map(|d| count(d.get("code")) as u8).collect();
    let steps = list("steps");
    Ok(Sweep {
        code: super::code_of(&codes),
        one_at_a_time: on("one_at_a_time"),
        vary: &values,
        trials: &all,
        codes: &codes,
        groups: &groups,
        work: (count(steps.first()), count(steps.get(1))),
        near,
    }
    .finish())
}
