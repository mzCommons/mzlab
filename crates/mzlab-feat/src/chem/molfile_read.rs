//! A V3000 molfile as the V2000 text the molfile readers of the graph work on (`graph::Mol::from_molfile`, `cut`, `mech`, `selection/1`), so
//! both formats give the same graph for the same molecule. A small reader of its own (no `mzlab-mol` reader, no hash map: the `.wasm` `molkit`
//! stays small): atoms with `CHG`, `RAD`, `MASS`, `VAL`, bonds, the `MRV_IMPLICIT_H` data groups, the counts line checked against the blocks.
//! The graph takes at most `MAX_ATOMS` atoms, far under the 999 a V2000 file holds, so nothing is lost; a bigger file is refused for its
//! size, one that cannot be read is an error with its reason, never an empty molecule. Wedges are not carried (the graph holds no stereo). A variable attachment (a `*` atom joined to the substituent by a bond with `ENDPTS=(n ...) ATTACH=ANY`)
//! is read as the substituent on the first end point: every end point gives the same formula and masses; `position_unknown` tells the caller.

use std::borrow::Cow;

use mzlab_core::elements;
use mzlab_core::error::{Error, Result};

use super::graph::MAX_ATOMS;

fn bad(parts: &[&str]) -> Error {
    Error::new("error.grafo.molfile").with(
        "message",
        ["molfile: "]
            .iter()
            .chain(parts)
            .copied()
            .collect::<String>(),
    )
}

/// Whitespace-separated tokens of a V3000 line, a `( ... )` list or a quoted text kept whole.
fn tokens(s: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quoted) = (Vec::new(), None, 0i32, false);
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth <= 0 && !quoted {
            out.extend(from.take().map(|f| &s[f..i]));
        } else {
            from.get_or_insert(i);
        }
    }
    out.extend(from.map(|f| &s[f..]));
    out
}

/// What the graph cannot hold, refused with its name (a V3000 file never loses data without a word).
fn unsupported(what: &[&str]) -> Error {
    let tail = " is not supported (the structure graph takes atoms, bonds, charges, isotopes, radicals, valences, stereo marks and implicit hydrogens)";
    bad(&[what, &[tail]].concat())
}

/// The `V30` lines of the record with their `-` continuations joined, without the prefix; any other line before `M  END` is refused.
fn logical_lines(record: &str) -> Result<Vec<String>> {
    let (mut out, mut open) = (Vec::new(), String::new());
    for l in record
        .lines()
        .skip(4)
        .take_while(|l| !l.starts_with("M  END"))
    {
        let Some(body) = l.strip_prefix("M  V30") else {
            return Err(unsupported(&["the line \"", l, "\""]));
        };
        match body.trim().strip_suffix('-') {
            Some(head) => open = open + head + " ",
            None => out.push(std::mem::take(&mut open) + body.trim()),
        }
    }
    if !open.is_empty() {
        return Err(bad(&["a continuation line is never ended"]));
    }
    Ok(out)
}

fn value<'a>(toks: &[&'a str], key: &str) -> Option<&'a str> {
    toks.iter()
        .find_map(|t| t.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
}

fn num<T: std::str::FromStr>(t: &str) -> Result<T> {
    t.parse().map_err(|_| bad(&[t, " is not a number"]))
}

type Props = Vec<(&'static str, usize, i64)>;

/// The `KEY=value` keywords of an atom or bond line, each one in `known` or refused by name.
fn keywords<'a>(toks: &[&'a str], known: &[&str], what: &str) -> Result<Vec<(&'a str, &'a str)>> {
    toks.iter()
        .map(|t| match t.split_once('=') {
            Some((k, v)) if known.contains(&k) => Ok((k, v)),
            _ => Err(unsupported(&[
                "the ",
                what,
                " keyword \"",
                t.split('=').next().unwrap_or(""),
                "\"",
            ])),
        })
        .collect()
}

/// The id and the V2000 atom line of the `i`-th atom line `t`; its charge, isotope and radical go to `props` (key, atom, value).
fn atom_line(t: &[&str], l: &str, i: usize, props: &mut Props) -> Result<(usize, String)> {
    if t.len() < 5 {
        return Err(bad(&["the atom line \"", l, "\" is too short"]));
    }
    if i >= MAX_ATOMS {
        return Err(Error::new("error.grafo.tooBig").with("max", MAX_ATOMS));
    }
    let (el, mass) = match t[1] {
        "D" => ("H", 2),
        "T" => ("H", 3),
        e => (e, 0),
    };
    // a symbol that is no element; the readers of the V2000 text apply their own rules to the elements (mech takes explicit H)
    if elements::nuclide(el, None).is_none() {
        return Err(Error::new("error.grafo.element").with("element", el));
    }
    // the sixth field is the atom-atom mapping number: 0 or absent
    let rest = t.get(5..).unwrap_or(&[]);
    let rest = match rest.split_first() {
        Some((m, tail)) if !m.contains('=') => {
            if *m != "0" {
                return Err(unsupported(&["an atom-atom mapping number"]));
            }
            tail
        }
        _ => rest,
    };
    let kw = keywords(rest, &["CHG", "RAD", "MASS", "VAL", "CFG"], "atom")?;
    let get = |key: &str| kw.iter().find(|k| k.0 == key).map(|k| k.1);
    let mass = get("MASS").map_or(Ok(mass), |m| num::<f64>(m).map(|m| m.round() as i64))?;
    let valence = match get("VAL").map(num::<i64>).transpose()? {
        Some(-1) => 15,
        Some(v @ 0..=14) => v,
        Some(v) => {
            return Err(bad(&[
                "the valence ",
                &v.to_string(),
                " of an atom is not -1 to 14",
            ]))
        }
        None => 0,
    };
    let parity = get("CFG").map(num::<u8>).transpose()?.unwrap_or(0);
    for key in ["CHG", "RAD"] {
        let v = get(key).map(num::<i64>).transpose()?.filter(|v| *v != 0);
        props.extend(v.map(|v| (if key == "CHG" { "M  CHG" } else { "M  RAD" }, i, v)));
    }
    if mass != 0 {
        props.push(("M  ISO", i, mass));
    }
    let xyz = [num::<f64>(t[2])?, num::<f64>(t[3])?, num::<f64>(t[4])?];
    let line = format!(
        "{:>10.4}{:>10.4}{:>10.4} {el:<3} 0  0{parity:>3}  0  0{valence:>3}  0  0  0  0  0  0\n",
        xyz[0], xyz[1], xyz[2]
    );
    Ok((num(t[0])?, line))
}

/// The V2000 bond line of the bond line `t`, its atoms looked up in `ids`. Only the types 1 to 4 and the stereo mark (`CFG`) are
/// carried; any other type (a query, coordination or hydrogen bond) or keyword is refused.
fn bond_line(t: &[&str], l: &str, ids: &[usize]) -> Result<String> {
    if t.len() < 4 {
        return Err(bad(&["the bond line \"", l, "\" is too short"]));
    }
    let at = |s: &str| -> Result<usize> {
        let id: usize = num(s)?;
        ids.iter()
            .position(|x| *x == id)
            .ok_or_else(|| bad(&["a bond names the unknown atom ", s]))
    };
    let ty = num::<u32>(t[1])?;
    if !(1..=4).contains(&ty) {
        return Err(unsupported(&["the bond type ", &ty.to_string()]));
    }
    let kw = keywords(&t[4..], &["CFG"], "bond")?;
    // wedge up/down as V2000 writes them (1, 6); "either" is 4 on a single bond and 3 on a double one
    let stereo = match (kw.first().map(|k| num::<u8>(k.1)).transpose()?, ty) {
        (Some(1), _) => 1,
        (Some(3), _) => 6,
        (Some(2), 2) => 3,
        (Some(2), _) => 4,
        _ => 0,
    };
    Ok(format!(
        "{:>3}{:>3}{ty:>3}{stereo:>3}  0  0  0\n",
        at(t[2])? + 1,
        at(t[3])? + 1
    ))
}

/// True when a V3000 file holds a variable attachment (`ENDPTS`): the substituent sits on one of several atoms, which one is not known.
#[cfg(feature = "sel")]
pub(super) fn position_unknown(mf: &str) -> bool {
    mf.lines().nth(3).is_some_and(|c| c.contains("V3000"))
        && mf
            .split("\n$$$$")
            .next()
            .unwrap_or("")
            .lines()
            .take_while(|l| !l.starts_with("M  END"))
            .any(|l| l.starts_with("M  V30") && tokens(l).iter().any(|t| t.starts_with("ENDPTS=")))
}

/// The bond line `t` of a variable attachment as a plain bond from its substituent to the first end point, and the star atom it replaces.
/// The star atom must be one of `stars`, the end points real atoms of `ids`, the count right and `ATTACH=ANY` stated.
fn endpts_bond(
    t: &[&str],
    l: &str,
    ids: &[usize],
    stars: &[usize],
) -> Result<(Vec<String>, usize)> {
    let list: Vec<&str> = value(t, "ENDPTS")
        .unwrap_or("")
        .trim_matches(['(', ')'])
        .split_whitespace()
        .collect();
    let ends: Vec<usize> = list.iter().skip(1).map(|e| num(e)).collect::<Result<_>>()?;
    if t.len() != 6
        || value(t, "ATTACH") != Some("ANY")
        || list.first().map(|n| num::<usize>(n)).transpose()? != Some(ends.len())
        || ends.is_empty()
        || ends.iter().any(|e| !ids.contains(e))
    {
        return Err(bad(&[
            "the variable attachment \"",
            l,
            "\" is not ENDPTS=(n atoms...) ATTACH=ANY on real atoms",
        ]));
    }
    let (a, b): (usize, usize) = (num(t[2])?, num(t[3])?);
    let (star, sub) = match (stars.contains(&a), stars.contains(&b)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => {
            return Err(bad(&[
                "the variable attachment \"",
                l,
                "\" needs one star atom and one substituent",
            ]))
        }
    };
    Ok((
        vec![
            t[0].into(),
            t[1].into(),
            sub.to_string(),
            ends[0].to_string(),
        ],
        star,
    ))
}

/// The `M  CHG`, `M  ISO` and `M  RAD` lines of `props`, eight atoms to a line.
fn prop_lines(props: &Props) -> String {
    let mut out = String::new();
    for key in ["M  CHG", "M  ISO", "M  RAD"] {
        let mine: Vec<_> = props.iter().filter(|p| p.0 == key).collect();
        for chunk in mine.chunks(8) {
            out += &format!("{key}{:>3}", chunk.len());
            for (_, i, v) in chunk {
                out += &format!(" {:>3} {v:>3}", i + 1);
            }
            out += "\n";
        }
    }
    out
}

/// The hydrogens of an `MRV_IMPLICIT_H` data group, written as the V2000 data group the graph reader takes (it checks the count).
fn data_groups(groups: &[Vec<&str>], ids: &[usize]) -> String {
    let (mut out, mut g) = (String::new(), 0);
    for t in groups {
        let data = value(t, "FIELDDATA").unwrap_or("").trim_matches('"');
        if value(t, "FIELDNAME") != Some("MRV_IMPLICIT_H") || !data.starts_with("IMPL_H") {
            continue;
        }
        let list = value(t, "ATOMS").unwrap_or("").trim_matches(['(', ')']);
        for id in list.split_whitespace().skip(1) {
            if let Some(a) = id
                .parse()
                .ok()
                .and_then(|id: usize| ids.iter().position(|x| *x == id))
            {
                g += 1;
                out += &format!(
                    "M  STY  1 {g:>3} DAT\nM  SAL {g:>3}  1 {:>3}\nM  SDT {g:>3} MRV_IMPLICIT_H\nM  SED {g:>3} {data}\n",
                    a + 1
                );
            }
        }
    }
    out
}

/// The id of the star atom line `t` (six fields, no keyword: a dropped property would be a silent loss).
fn star_atom(t: &[&str], l: &str) -> Result<usize> {
    if t.len() < 6 {
        return Err(bad(&["the star atom line \"", l, "\" is too short"]));
    }
    keywords(&t[6..], &[], "star atom")?;
    num(t[0])
}

/// The plain bond line of a variable attachment; its star atom goes to `used`. Two attachments are refused: they could compete for one
/// end point, and the formula would then depend on the order of the lists.
fn variable_bond(
    t: &[&str],
    l: &str,
    ids: &[usize],
    stars: &[usize],
    used: &mut Vec<usize>,
) -> Result<String> {
    if !used.is_empty() {
        return Err(unsupported(&["more than one variable attachment"]));
    }
    let (own, star) = endpts_bond(t, l, ids, stars)?;
    used.push(star);
    let own: Vec<&str> = own.iter().map(String::as_str).collect();
    bond_line(&own, l, ids)
}

/// The star atoms must all be used by a variable bond (none vanishes without a word) and the counts line must match the blocks
/// (a file cut short must not read as a smaller molecule); `blocks` is the atoms, star atoms and bonds read.
fn check_counts(
    counts: Option<(usize, usize)>,
    blocks: (usize, usize, usize),
    stars: &[usize],
    used: &[usize],
) -> Result<()> {
    if let Some(s) = stars.iter().find(|s| !used.contains(s)) {
        return Err(unsupported(&["the star atom ", &s.to_string()]));
    }
    let (atoms, nb) = (blocks.0 + blocks.1, blocks.2);
    if let Some(c) = counts.filter(|c| *c != (atoms, nb)) {
        let n = |x: usize| x.to_string();
        return Err(bad(&[
            "the V3000 counts line says ",
            &n(c.0),
            " atoms and ",
            &n(c.1),
            " bonds, the blocks hold ",
            &n(atoms),
            " and ",
            &n(nb),
        ]));
    }
    Ok(())
}

/// `mf` itself when it is not V3000, else its V2000 text.
pub(super) fn v2000(mf: &str) -> Result<Cow<'_, str>> {
    if !mf.lines().nth(3).is_some_and(|c| c.contains("V3000")) {
        return Ok(Cow::Borrowed(mf));
    }
    let record = mf.split("\n$$$$").next().unwrap_or("");
    let (mut counts, mut block) = (None, "");
    let (mut ids, mut atoms, mut bonds) = (
        Vec::<usize>::new(),
        Vec::<String>::new(),
        Vec::<String>::new(),
    );
    let mut groups: Vec<Vec<&str>> = Vec::new();
    // `*` atoms of variable attachments: not atoms of the graph, each replaced by its first end point
    let (mut stars, mut used) = (Vec::<usize>::new(), Vec::<usize>::new());
    let mut props = Props::new();
    let lines = logical_lines(record)?;
    for l in &lines {
        let t = tokens(l);
        match (t.first().copied(), t.get(1).copied()) {
            (Some("COUNTS"), _) => {
                let c = (
                    num::<usize>(t.get(1).unwrap_or(&""))?,
                    num::<usize>(t.get(2).unwrap_or(&""))?,
                );
                if c.0 > MAX_ATOMS {
                    return Err(Error::new("error.grafo.tooBig").with("max", MAX_ATOMS));
                }
                counts = Some(c);
            }
            (Some("BEGIN"), Some(b @ ("CTAB" | "ATOM" | "BOND" | "SGROUP"))) => block = b,
            (Some("BEGIN"), b) => {
                return Err(unsupported(&["the ", b.unwrap_or(""), " block"]));
            }
            (Some("END"), _) => block = "",
            _ if block == "ATOM" && t.get(1) == Some(&"*") => stars.push(star_atom(&t, l)?),
            _ if block == "ATOM" => {
                let (id, line) = atom_line(&t, l, atoms.len(), &mut props)?;
                ids.push(id);
                atoms.push(line);
            }
            _ if block == "BOND" && value(&t, "ENDPTS").is_some() => {
                bonds.push(variable_bond(&t, l, &ids, &stars, &mut used)?)
            }
            _ if block == "BOND" => bonds.push(bond_line(&t, l, &ids)?),
            _ if block == "SGROUP" => {
                // only the data group that says which aromatic atom carries a hydrogen
                if t.get(1) != Some(&"DAT") || value(&t, "FIELDNAME") != Some("MRV_IMPLICIT_H") {
                    return Err(unsupported(&["the SGROUP line \"", l, "\""]));
                }
                groups.push(t);
            }
            _ => return Err(unsupported(&["the line \"", l, "\""])),
        }
    }
    if atoms.is_empty() {
        return Err(bad(&["the V3000 file has no atoms"]));
    }
    check_counts(
        counts,
        (atoms.len(), stars.len(), bonds.len()),
        &stars,
        &used,
    )?;
    let mut out = format!(
        "{}\n  mzLab\n\n{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n",
        mf.lines().next().unwrap_or(""),
        atoms.len(),
        bonds.len()
    );
    out += &(atoms.concat() + &bonds.concat() + &prop_lines(&props) + &data_groups(&groups, &ids));
    Ok(Cow::Owned(out + "M  END\n"))
}
