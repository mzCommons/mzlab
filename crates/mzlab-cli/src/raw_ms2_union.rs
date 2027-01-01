//! `raw ms2 parent A B C`: the groups of each file put together, as the key `union` of the document (`mzlab_core::rawms2_union`, the same function as the page).
//! The command reads the keys of the groups from what each file answered (its rows and `control.groups`) and hands them to the route as text, so the numbers are
//! the ones written in the document, rounded as they are there.

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};
use mzlab_core::rawms2::Ask;
use mzlab_core::routes::Query;

/// What one file found: `(precursor, rt, log10 chance)` of each group and `(precursor, rt)` of the groups of each moved set.
#[derive(Default)]
pub(crate) struct Keys {
    real: Vec<(f64, f64, f64)>,
    control: Vec<Vec<(f64, f64)>>,
}

fn pair(v: &Value) -> Option<(f64, f64)> {
    Some((v.at(0)?.f64()?, v.at(1)?.f64()?))
}

/// The keys of one file from its entry (the members of its first sample) and its rows; what is not there gives nothing.
pub(crate) fn keys(entry: &str, rows: &[String]) -> Keys {
    let control = parse(entry.as_bytes()).ok().and_then(|e| {
        e.get("samples")?
            .at(0)?
            .get("control")?
            .get("groups")
            .map(|g| {
                g.arr()
                    .iter()
                    .map(|a| a.arr().iter().filter_map(pair).collect())
                    .collect()
            })
    });
    let real = rows
        .iter()
        .filter_map(|r| {
            let v = parse(r.as_bytes()).ok()?;
            Some((
                v.get("precursor_mz")?.f64()?,
                v.get("rt")?.f64()?,
                v.get("log10_p")?.f64()?,
            ))
        })
        .collect();
    Keys {
        real,
        control: control.unwrap_or_default(),
    }
}

/// Keeps the keys of a file that answered `op=parent`, by its place in the entries.
pub(crate) fn collect(
    all: &mut Vec<(usize, Keys)>,
    at: usize,
    op: mzlab_core::rawms2::Op,
    entry: &str,
    rows: &[String],
) {
    if op == mzlab_core::rawms2::Op::Parent {
        all.push((at, keys(entry, rows)));
    }
}

/// The text `"union":{...},` for the document, empty for another op or fewer than two files that answered.
pub(crate) fn part(ask: &Ask, n_files: usize, found: &[(usize, Keys)]) -> Result<String> {
    let Some(pd) = ask.parent.as_ref() else {
        return Ok(String::new());
    };
    Ok(text(pd.mz, n_files, found)?.map_or(String::new(), |u| format!("\"union\":{u},")))
}

/// The key `union` for `n_files` entries of the document: the groups of the files that answered (by their place in `files`), `None` when fewer than two did.
pub(crate) fn text(parent: f64, n_files: usize, found: &[(usize, Keys)]) -> Result<Option<String>> {
    if found.len() < 2 {
        return Ok(None);
    }
    let (mut real, mut ctl) = (Vec::new(), Vec::new());
    for (f, k) in found {
        real.extend(k.real.iter().map(|(p, t, l)| format!("{f}:{p}:{t}:{l}")));
        for (a, groups) in k.control.iter().enumerate() {
            ctl.extend(groups.iter().map(|(p, t)| format!("{a}:{f}:{p}:{t}")));
        }
    }
    let q = format!(
        "op=union&parent={parent}&files={n_files}&real={}&ctl={}",
        real.join(","),
        ctl.join(",")
    );
    let ask = Ask::of(&Query::parse(&q))?;
    let o = mzlab_core::rawms2_union::union_of(ask.union.as_ref().unwrap());
    Ok(Some(format!(
        "{{{},\"summary\":{},\"rows\":[{}]}}",
        o.members,
        o.summary,
        o.rows.join(",")
    )))
}
