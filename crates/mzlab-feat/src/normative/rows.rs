//! The rows of one regulatory list: an entry becomes one A1+ row per CAS number, resolved or not, and the list gets its coverage counts and its
//! unresolved log. Used by `normative build` (CLI) and by `official::import` (your own file).

use crate::attributio::frame::to_csv;
use crate::attributio::reglists::schema::SCHEMA;
use mzlab_core::sortc;

use super::entry::{cas_tokens, Entry, Kind};
use super::resolve::{Found, Res, Resolver};

/// What the rows need of a list: its id and its tags (`citation`, `version_date`, ...).
pub struct ListSrc<'a> {
    pub id: &'a str,
    pub tags: &'a [(String, String)],
}

/// The columns after schema A1.
pub const EXTRA: [&str; 5] = ["entry_ref", "ec", "dtxsid", "form", "status"];

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Coverage {
    pub entries: usize,
    pub screenable: usize,
    pub groups: usize,
    pub uvcb: usize,
    pub inorganic: usize,
    pub unresolved: usize,
}

pub struct Built {
    pub id: String,
    pub csv: String,
    pub coverage: Coverage,
    pub unresolved: Vec<[String; 5]>,
}

/// Where an entry comes from, for the columns that do not depend on the structure.
struct RowCtx<'a> {
    src: &'a ListSrc<'a>,
    e: &'a Entry,
    version: &'a str,
    access: &'a str,
}

fn make_row(c: &RowCtx, cas: &str, f: Option<&Found>, status: &str, group: &str) -> Vec<String> {
    let (src, e, list_version, access) = (c.src, c.e, c.version, c.access);
    let tag = |t: &str| {
        src.tags
            .iter()
            .find(|(k, _)| k == t)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };

    let mut r = vec![String::new(); SCHEMA.len() + EXTRA.len()];
    let mut set = |c: &str, v: &str| {
        let i = SCHEMA
            .iter()
            .chain(EXTRA.iter())
            .position(|x| *x == c)
            .expect("column");
        r[i] = v.to_string();
    };
    set("list_id", src.id);
    set("list_version", list_version);
    set("access_date", access);
    set("source", tag("citation"));
    set("name", &e.name);
    set("cas", cas);
    set("list_attribute", &e.attr);
    set("resolved_by", f.map_or("unresolved", |f| f.by));
    set("entry_ref", &e.entry_ref);
    set("ec", &e.ec);
    set("dtxsid", &e.dtxsid);
    set("status", status);
    if let Some(f) = f {
        for (c, v) in [
            ("pubchem_cid", f.cid.as_str()),
            ("inchikey", &f.inchikey),
            ("inchikey_skeleton", &f.skeleton),
            ("smiles", &f.smiles),
            ("formula", &f.formula),
            ("mono_mass", &f.mono_mass),
            ("form", f.form),
        ] {
            set(c, v);
        }
    }
    if !group.is_empty() {
        set("parent", "");
        set("tp_reference", group);
    }
    r
}

/// The structure an entry carries itself (`law_key` and `smiles`): formula and mass are computed from the SMILES.
fn given(e: &Entry) -> Option<Found> {
    if e.law_key.is_empty() || e.smiles.is_empty() {
        return None;
    }
    let (formula, mono_mass) = super::resolve::formula_mass(&e.smiles).or_else(|| {
        let f = mzlab_core::elements::parse_formula(&e.formula).ok()?;
        Some((
            mzlab_core::elements::fmt(&f),
            format!("{:.6}", mzlab_core::elements::mass(&f)),
        ))
    })?;
    Some(Found {
        inchikey: e.law_key.clone(),
        skeleton: super::resolve::skeleton_of(&e.law_key),
        smiles: e.smiles.clone(),
        formula,
        mono_mass,
        cid: e.cid.clone(),
        form: "as_listed",
        by: "list",
    })
}

fn attr_column() -> usize {
    SCHEMA
        .iter()
        .position(|c| *c == "list_attribute")
        .expect("column")
}

pub fn rows_of(
    src: &ListSrc,
    e: &Entry,
    res: &Resolver,
    list_version: &str,
    access: &str,
    resolve: bool,
) -> Vec<(Vec<String>, Option<String>)> {
    let ctx = RowCtx {
        src,
        e,
        version: list_version,
        access,
    };
    let row = |cas: &str, f: Option<&Found>, status: &str, group: &str| {
        make_row(&ctx, cas, f, status, group)
    };
    let tokens = cas_tokens(&e.cas);
    let structure_rows = matches!(e.kind, Kind::Structure | Kind::Group)
        && (!tokens.is_empty() || e.kind == Kind::Structure);
    if !structure_rows {
        let mut r = row(&e.cas, None, e.kind.word(), "");
        if !e.attr_by_cas.is_empty() {
            r[attr_column()] = e.attr_by_cas.join(" | ");
        }
        return vec![(r, None)];
    }
    let group = if e.kind == Kind::Group {
        e.name.as_str()
    } else {
        e.group_entry.as_str()
    };
    let one = |cas: &str| -> (Vec<String>, Option<String>) {
        // a structure given by the list itself needs no resolver, so it is kept even with `resolve` off
        if let Some(f) = given(e) {
            return (row(cas, Some(&f), "screenable", group), None);
        }
        if !resolve {
            return (
                row(cas, None, "unresolved", group),
                Some("resolution skipped".into()),
            );
        }
        match res.resolve(src.id, &e.entry_ref, cas, &e.dtxsid, &e.law_key) {
            Res::Found(f) => (row(cas, Some(&f), "screenable", group), None),
            Res::Unresolved(why) => (row(cas, None, "unresolved", group), Some(why)),
        }
    };
    if tokens.is_empty() {
        vec![one("")]
    } else {
        tokens
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let (mut r, why) = one(t);
                if let Some(own) = e.attr_by_cas.get(i) {
                    r[attr_column()].clone_from(own);
                }
                (r, why)
            })
            .collect()
    }
}

pub fn build_list(
    src: &ListSrc,
    entries: &[Entry],
    access: &str,
    res: &Resolver,
    resolve: bool,
) -> Built {
    let version = src
        .tags
        .iter()
        .find(|(k, _)| k == "version_date")
        .map_or("", |(_, v)| v.as_str());
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut unresolved = Vec::new();
    let mut cov = Coverage {
        entries: entries.len(),
        ..Coverage::default()
    };
    for e in entries {
        match e.kind {
            Kind::Group => cov.groups += 1,
            Kind::Uvcb => cov.uvcb += 1,
            Kind::Inorganic => cov.inorganic += 1,
            Kind::Structure => {}
        }
        for (r, why) in rows_of(src, e, res, version, access, resolve) {
            let status = r[SCHEMA.len() + 4].clone();
            if status == "screenable" {
                cov.screenable += 1;
            } else if status == "unresolved" {
                cov.unresolved += 1;
                unresolved.push([
                    src.id.to_string(),
                    e.entry_ref.clone(),
                    e.name.clone(),
                    r[5].clone(),
                    why.unwrap_or_default(),
                ]);
            }
            rows.push(r);
        }
    }
    let key = |r: &Vec<String>| {
        (
            r[SCHEMA.len()].clone(),
            r[8].clone(),
            r[4].clone(),
            r[5].clone(),
        )
    };
    sortc::any_by_key(&mut rows, key);
    rows.dedup();
    sortc::any_by(&mut unresolved, |a, b| a.cmp(b));
    unresolved.dedup();
    let cols: Vec<String> = SCHEMA
        .iter()
        .chain(EXTRA.iter())
        .map(|s| s.to_string())
        .collect();
    Built {
        id: src.id.to_string(),
        csv: to_csv(&cols, &rows, ';'),
        coverage: cov,
        unresolved,
    }
}
