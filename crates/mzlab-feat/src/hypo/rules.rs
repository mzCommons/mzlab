//! The photocatalytic rules as data: `TP_Mine/data/regole_tp_3.json`, format `regole_tp/3` (profiles, mechanistic classes, preconditions on the functional
//! groups of the parent: `docs/schemi/regole_tp-3.json`, `docs/agenti/mzfeat.md`); an older version is refused, never converted.
//! A rule is a signed change of formula; the lists can be replaced without touching the code.

use std::collections::BTreeMap;

use mzlab_core::elements::parse_term;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};

pub const FORMAT: &str = "regole_tp";
/// The only version read (`regole_tp/3`); `/1` and `/2` files are refused with `error.hypo.rulesVersion`.
pub const VERSION: u32 = 3;

/// Signed element counts (a change of formula, or a formula), ordered by element symbol.
pub type Counts = BTreeMap<String, i64>;

/// Where the product elutes against the parent (reversed phase).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    MorePolar,
    LessPolar,
    Free,
}

impl Dir {
    /// The direction a change of logP points to: positive (more lipophilic) = less polar; within `margin` of 0 = free.
    pub fn from_delta_logp(delta: f64, margin: f64) -> Dir {
        if delta > margin {
            Dir::LessPolar
        } else if delta < -margin {
            Dir::MorePolar
        } else {
            Dir::Free
        }
    }

    /// Does a measured change of logP agree with this direction? `None` when either is undecided (a free direction, or a change within `margin`).
    pub fn agrees(self, delta_logp: f64, margin: f64) -> Option<bool> {
        match (self, Dir::from_delta_logp(delta_logp, margin)) {
            (Dir::Free, _) | (_, Dir::Free) => None,
            (a, b) => Some(a == b),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub delta: Counts,
    pub delta_text: String,
    pub max_steps: u8,
    /// Prediction level of the rule: 2 literature, 3 class, 4 generic.
    pub level: u8,
    pub source: String,
    pub dir: Dir,
    /// Elements that the parent must have: all of `all` (with at least that count), at least one of `any`.
    pub all: Counts,
    pub any: Vec<String>,
    /// Mechanistic class (the id when the file gives none).
    pub class: String,
    /// Functional groups the parent must have (all of `groups_all`, one of `groups_any`); a rule with groups is used only when the structure is known.
    pub groups_all: Vec<String>,
    pub groups_any: Vec<String>,
    /// Functional groups the product has because of this rule (`creates`): the reaction network (`HypoParams::rule_network`) lets a later step of the same
    /// path use them in its `groups` conditions. Empty for a rule that makes none, or when the data do not say.
    pub creates: Vec<String>,
    /// A rule for when the structure is not known: left out when it is (the rules with groups say it better).
    pub fallback: bool,
}

#[derive(Debug, Clone)]
pub struct Rules {
    pub rules: Vec<Rule>,
    /// Version of the file read (always `VERSION`).
    pub version: u32,
    /// Profile of the rules.
    pub profile: String,
}

fn bad(what: &str) -> Error {
    Error::new("error.hypo.rulesFormat").with("what", what)
}

/// '+O', '-H2', '-Cl+H', '+C2H4O' -> signed counts (as the `parse_delta` of mzFinder).
pub fn parse_delta(text: &str) -> Result<Counts> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = if t.starts_with(['+', '-']) {
        t
    } else {
        format!("+{t}")
    };
    let mut out = Counts::new();
    let mut sign = 1i64;
    let mut body = String::new();
    let flush = |sign: i64, body: &mut String, out: &mut Counts| -> Result<()> {
        if body.is_empty() {
            return Ok(());
        }
        for (el, n) in parse_term(body)? {
            *out.entry(el).or_insert(0) += sign * n as i64;
        }
        body.clear();
        Ok(())
    };
    for c in t.chars() {
        if c == '+' || c == '-' {
            flush(sign, &mut body, &mut out)?;
            sign = if c == '+' { 1 } else { -1 };
        } else {
            body.push(c);
        }
    }
    flush(sign, &mut body, &mut out)?;
    out.retain(|_, n| *n != 0);
    Ok(out)
}

fn dir_of(s: &str) -> Result<Dir> {
    match s {
        "more_polar" => Ok(Dir::MorePolar),
        "less_polar" => Ok(Dir::LessPolar),
        "free" => Ok(Dir::Free),
        _ => Err(bad("rt_direction")),
    }
}

fn counts_of(v: Option<&Value>) -> Result<Counts> {
    let mut out = Counts::new();
    if let Some(Value::Obj(o)) = v {
        for (k, n) in o {
            out.insert(k.clone(), n.f64().ok_or_else(|| bad("requires"))? as i64);
        }
    }
    Ok(out)
}

fn rule_of(v: &Value) -> Result<Rule> {
    let text = |k: &str| v.get(k).and_then(Value::str).ok_or_else(|| bad(k));
    let id = text("id")?.to_string();
    let delta_text = text("formula_delta")?.to_string();
    let delta =
        parse_delta(&delta_text).map_err(|_| Error::new("error.hypo.rule").with("id", &id))?;
    let source = text("source")?;
    if source != "transformation_table"
        && !source.starts_with("lit:")
        && !source.starts_with("class:")
    {
        return Err(bad("source"));
    }
    let num = |k: &str| {
        v.get(k)
            .and_then(Value::f64)
            .map(|x| x as u8)
            .ok_or_else(|| bad(k))
    };
    let need = v.get("requires");
    let names = |a: Option<&Value>| -> Vec<String> {
        a.map(|a| {
            a.arr()
                .iter()
                .filter_map(|x| x.str().map(String::from))
                .collect()
        })
        // fixed size: a rule text, empty when absent
        .unwrap_or_default()
    };
    let list = |k: &str| names(need.and_then(|n| n.get(k)));
    Ok(Rule {
        id: id.clone(),
        delta,
        delta_text,
        max_steps: num("max_steps")?.max(1),
        level: num("prediction_level")?,
        source: source.to_string(),
        dir: dir_of(text("rt_direction")?)?,
        all: counts_of(need.and_then(|n| n.get("all")))?,
        any: list("any"),
        class: text("class").map_or_else(|_| id.clone(), String::from),
        groups_all: list("groups"),
        groups_any: list("groups_any"),
        creates: names(v.get("creates")),
        fallback: v.get("fallback").and_then(Value::bool).unwrap_or(false),
    })
}

fn rules_of(v: &Value, key: &str) -> Result<Vec<Rule>> {
    v.get(key)
        .map(Value::arr)
        .unwrap_or(&[])
        .iter()
        .map(rule_of)
        .collect()
}

/// The rules of one profile of the file, those it inherits first.
fn profile_rules(v: &Value, name: &str) -> Result<Vec<Rule>> {
    let prof = v
        .get("profiles")
        .and_then(|p| p.get(name))
        .ok_or_else(|| Error::new("error.hypo.profile").with("profile", name))?;
    if prof.get("frozen").and_then(Value::bool) == Some(true) {
        return Err(Error::new("error.hypo.profileFrozen").with("profile", name));
    }
    let mut rules = Vec::new();
    if let Some(base) = prof.get("inherits").and_then(Value::str) {
        let b = v
            .get("profiles")
            .and_then(|p| p.get(base))
            .ok_or_else(|| Error::new("error.hypo.profile").with("profile", base))?;
        rules = rules_of(b, "rules")?;
    }
    rules.extend(rules_of(prof, "rules")?);
    Ok(rules)
}

impl Rules {
    /// Reads a `regole_tp` file with its default profile; another format or a newer version is refused with an i18n error.
    pub fn parse(bytes: &[u8]) -> Result<Rules> {
        Self::parse_profile(bytes, None)
    }

    /// The rules the products of a `tp.link` were made with: the profile its `interp` meta names, else the default one. A profile of the user's own
    /// rule file that `bytes` does not have reads as the default one.
    pub fn parse_for(bytes: &[u8], interp: &Value) -> Result<Rules> {
        let named = interp
            .get("parent")
            .and_then(|p| p.get("profile"))
            .and_then(Value::str);
        match named.map(|p| Self::parse_profile(bytes, Some(p))) {
            Some(Ok(rules)) => Ok(rules),
            _ => Self::parse(bytes),
        }
    }

    /// The same with a profile of the file (`None` = the default one). A profile that is frozen (no data yet) or missing is refused. A profile can inherit (`inherits`) the rules of another.
    /// Several profiles joined with `+` (`photocatalysis+chlorination`) give all their rules together: a reaction that two of them share (by `id`, as when one inherits the other) counts once, and a
    /// single name reads exactly as before.
    pub fn parse_profile(bytes: &[u8], profile: Option<&str>) -> Result<Rules> {
        let v = json::parse(bytes).map_err(|_| bad("json"))?;
        if v.get("format").and_then(Value::str) != Some(FORMAT) {
            return Err(bad("format"));
        }
        let found = v.get("version").and_then(Value::f64).unwrap_or(0.0) as u32;
        if found != VERSION {
            return Err(Error::new("error.hypo.rulesVersion")
                .with("found", found)
                .with("need", VERSION));
        }
        let asked = profile
            .or_else(|| v.get("default_profile").and_then(Value::str))
            .unwrap_or("");
        let names: Vec<&str> = asked.split('+').map(str::trim).collect();
        let mut rules: Vec<Rule> = Vec::new();
        for name in &names {
            let more = profile_rules(&v, name)?;
            let before = rules.len();
            for r in more {
                if rules[..before].iter().all(|x| x.id != r.id) {
                    rules.push(r);
                }
            }
        }
        Ok(Rules {
            rules,
            version: found,
            profile: names.join("+"),
        })
    }

    /// Does the parent have what the class rule needs? Its elements, and its functional groups when the structure is known (`groups`): a rule with
    /// groups is used only then, a `fallback` rule only without.
    pub fn applies(&self, r: &Rule, parent: &Counts, groups: Option<&[String]>) -> bool {
        let n = |e: &str| parent.get(e).copied().unwrap_or(0);
        let has = |g: &String| groups.is_some_and(|l| l.contains(g));
        let by_structure = !r.groups_all.is_empty() || !r.groups_any.is_empty();
        if (groups.is_some() && r.fallback) || (groups.is_none() && by_structure) {
            return false;
        }
        r.all.iter().all(|(e, k)| n(e) >= *k)
            && (r.any.is_empty() || r.any.iter().any(|e| n(e) > 0))
            && r.groups_all.iter().all(has)
            && (r.groups_any.is_empty() || r.groups_any.iter().any(has))
    }
}
