//! What `tp.generate` does, shared by the native executor (`mzlab-cli`, `flow_generate.rs`) and the browser (the export `tp_generate` below): the parent file, the
//! parameters of the hypotheses and the registry `hypotheses/3`. The structure graph of a SMILES comes in as text (the CLI makes it with `chem`, the page with the
//! `molkit` .wasm), so this module needs no chemistry. The same goes for `tp.link@2` up to the proofs (`link_evidence`, export `tp_link_evidence`): the interpretation of
//! the rows comes after, from the `LinkRun` this gives (`interp.rs`).

use super::run::{self, RowSources};
use mzlab_core::budget::MemBudget;
use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{parse, Out, Value};
use mzlab_feat::hypo::chains::{self, PolymerSpec};
use mzlab_feat::hypo::m2obs::M2Obs;
use mzlab_feat::hypo::{
    biot, generate, m2obs, HypoParams, Imported, Inputs, Registry, Rules, Structure, ADDUCTS,
};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series_parent;
use mzlab_feat::slabs::Stored;
use mzlab_feat::store::Slice;
use mzlab_feat::tp::TpRoles;
use std::collections::BTreeSet;

// `lib.rs` is at its line limit, so the Dig inputs of `tp.dig_lr` (shared by the CLI and the browser) hang here.
#[path = "run_dig.rs"]
pub mod dig;

/// The parent file as written: a JSON `{"formula"|"neutral", "smiles", "rt", "profile"}`, or one line with a formula (written as `elements::fmt` writes it) or a SMILES.
/// `formula` is empty when the file gives only a SMILES.
pub struct ParentFile {
    pub formula: String,
    pub smiles: String,
    pub rt: Option<f64>,
    /// The set of reactions to use (`profiles` of the rule file), empty for the one the rules call their own.
    pub profile: String,
    /// The adduct of the parent ion when the file says a valid one, else `[M+H]+` (its sign is the polarity of the products).
    pub adduct: String,
    /// A polymer parent (`{"polymer": {"smiles"|"unit", "n", "ends", "loss"}}`): the products of its short chains are searched (`hypo::chains`).
    pub polymer: Option<PolymerSpec>,
}

pub fn read_parent(bytes: &[u8]) -> ParentFile {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    let json = parse(text.as_bytes()).ok().filter(|v| {
        ["rt", "formula", "neutral", "smiles", "polymer"]
            .iter()
            .any(|k| v.get(k).is_some())
    });
    if let Some(v) = &json {
        let s = |k: &str| {
            v.get(k)
                .and_then(Value::str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let formula = [s("formula"), s("neutral")]
            .into_iter()
            .find(|x| !x.is_empty())
            .unwrap_or_default();
        let rt = v.get("rt").and_then(Value::f64).filter(|t| t.is_finite());
        let adduct = Some(s("adduct"))
            .filter(|a| elements::ion_mz(0.0, a).is_some())
            .unwrap_or_else(|| "[M+H]+".into());
        return ParentFile {
            formula,
            smiles: s("smiles"),
            rt,
            profile: s("profile"),
            adduct,
            polymer: PolymerSpec::read(v),
        };
    }
    let line = text.lines().next().unwrap_or("").trim();
    let line = mzlab_core::formula_any::typed_formula(line).into_owned();
    // a formula is written as the engine writes it ("C13H24N4O3S"); "CCO" and "CC(C)O" are SMILES
    let is_formula = elements::parse_formula(&line).is_ok_and(|f| elements::fmt(&f) == line);
    if is_formula {
        ParentFile {
            formula: line,
            smiles: String::new(),
            rt: None,
            profile: String::new(),
            adduct: "[M+H]+".into(),
            polymer: None,
        }
    } else {
        ParentFile {
            formula: String::new(),
            smiles: line,
            rt: None,
            profile: String::new(),
            adduct: "[M+H]+".into(),
            polymer: None,
        }
    }
}

/// The neutral formula of the parent over its structure text (empty without a SMILES): the one of the file, else the one of the structure.
pub fn parent_formula(p: &ParentFile, structure: &str) -> Result<String> {
    let own = if structure.is_empty() {
        String::new()
    } else {
        Structure::parse(structure)?.formula.unwrap_or_default()
    };
    let formula = if p.formula.is_empty() {
        own
    } else {
        p.formula.clone()
    };
    if formula.is_empty() {
        return Err(Error::new("error.hypo.noParent"));
    }
    Ok(formula)
}

/// The adduct of `ADDUCTS` written `name`; `None` for `auto` (the one of the polarity).
fn known_adduct(name: &str) -> Option<&'static str> {
    ADDUCTS.into_iter().find(|a| *a == name)
}

/// The parameters of `tp.generate` over `HypoParams::default()`; `get` gives the value a plan or a job set for a name.
pub fn hypo_params(get: &dyn Fn(&str) -> Option<Value>) -> HypoParams {
    let d = HypoParams::default();
    let num = |n: &str| get(n).and_then(|v| v.f64());
    let flag = |n: &str, dflt: bool| get(n).and_then(|v| v.bool()).unwrap_or(dflt);
    HypoParams {
        polarity: num("polarity").map_or(d.polarity, |v| if v < 0.0 { -1 } else { 1 }),
        adduct: get("adduct").and_then(|v| known_adduct(v.str()?)),
        max_steps: num("max_steps").map_or(d.max_steps, |v| v as u8),
        min_mz: num("min_mz").unwrap_or(d.min_mz),
        max_suspects: num("max_suspects").map_or(d.max_suspects, |v| v as usize),
        other_polarity: flag("other_polarity", d.other_polarity),
        nominal: flag("nominal", d.nominal),
        formula_filter: flag("formula_filter", d.formula_filter),
        filter_steps: num("filter_steps").map_or(d.filter_steps, |v| v as u8),
        m2_tol: num("m2_tol").unwrap_or(d.m2_tol),
        m2_ref: num("m2_ref"),
        m2_obs: None,
        max_per_generation: num("max_per_generation").map_or(d.max_per_generation, |v| v as usize),
        generation_log: flag("generation_log", d.generation_log),
        rule_network: flag("rule_network", d.rule_network),
    }
}

/// `hypotheses/3` text of a parent under the rules (`regole_tp_3.json` bytes) and the imported compounds (a BioTransformer list, `hypo::biot`): what the engine
/// could find, never a verdict.
pub fn generate_text(
    rules: &[u8],
    formula: &str,
    structure: &str,
    profile: Option<&str>,
    hp: &HypoParams,
    lists: &[biot::Parsed],
    isotopes: &[&[u8]],
) -> Result<String> {
    // the observed M+2/M of a `raw-isotopes/1` record becomes `m2_ref` (logged in the filter block)
    let mut hp = hp.clone();
    m2obs::apply(&mut hp, isotopes)?;
    let imported: Vec<Imported> = lists.iter().flat_map(|l| l.kept.iter().cloned()).collect();
    let log = if lists.is_empty() {
        String::new()
    } else {
        biot::log_json(lists)
    };
    Ok(registry_of(rules, formula, structure, profile, &hp, &imported)?.to_json_with(&log))
}

/// `hypotheses/3` text of a polymer parent: every short chain of the polymer and the products of the rules from each one (`hypo::chains`). The polymer is a
/// solid and its signal is not asked for, so there is no parent to find in the files; a text of this kind is for `tp.suspects`, not for `tp.link`.
pub fn generate_polymer_text(
    rules: &[u8],
    spec: &PolymerSpec,
    profile: Option<&str>,
    hp: &HypoParams,
) -> Result<String> {
    let rules = Rules::parse_profile(rules, profile)?;
    Ok(chains::generate(&rules, &spec.chains()?, hp)?.to_json())
}

/// The set of reactions of a link parent, `None` when it asks for none.
fn set<'a>(p: &'a LinkParent) -> Option<&'a str> {
    Some(p.profile).filter(|x| !x.is_empty())
}

/// The registry of a parent under the rules and the imported compounds.
fn registry_of(
    rules: &[u8],
    formula: &str,
    structure: &str,
    profile: Option<&str>,
    hp: &HypoParams,
    imported: &[Imported],
) -> Result<Registry> {
    let st = Structure::parse(structure)?;
    st.check_parent(formula)?;
    let inp = Inputs {
        parent: formula,
        suspects: None,
        families: &[],
        imported,
        fragments: &st.fragments,
        groups: st.groups.as_deref(),
    };
    // the profile the parent file asks for wins: the structure text of a SMILES carries none
    let rules = Rules::parse_profile(rules, profile.or(st.profile.as_deref()))?;
    generate(&rules, &inp, &st.ion_params(hp)?)
}

/// The parent of a link: neutral formula, SMILES (empty for a formula), the structure text of the SMILES and the time the parent file gives.
pub struct LinkParent<'a> {
    pub formula: &'a str,
    pub smiles: &'a str,
    pub structure: &'a str,
    pub rt: Option<f64>,
    /// The set of reactions of the rule file the parent file asks for, "" for the one the rules call their own.
    pub profile: &'a str,
}

/// What the proofs leave for the interpretation: the table with `tp/2`, the registry the search annotated, the parent as the interpretation reads it,
/// the polarity and the time of the parent, and the position of the infusion file in the series.
pub struct LinkRun {
    pub with_tp: Vec<u8>,
    pub registry: String,
    pub parent: String,
    pub polarity: i8,
    pub infusion: Option<usize>,
    /// The `parent_choice` member of the pairing document when several comparable rows of the parent mass existed (`parent_choice`), else None.
    pub choice: Option<String>,
}

/// The `tp-pairing/1` document of a link: the notes of the samples, and `parent_choice` when the parent was one of several comparable rows (`LinkRun::choice`).
/// The bytes `flow run` writes as the `pairing` output, in the site, the app and the CLI.
pub fn pairing_of(notes: &[mzlab_core::samples::PairNote], choice: Option<&str>) -> String {
    parent_choice::attach(mzlab_core::samples::pairing_doc(notes), choice)
}

/// The files of the series the link reads: the indexes, the stored peaks (twice: the hypotheses and the proofs each read them once), and a way to open an index.
pub struct Series<'a, I: ReadAt> {
    pub indexes: &'a mut [Index<I>],
    pub peaks: &'a mut dyn Stored,
    pub peaks_again: &'a mut dyn Stored,
    pub open: &'a mut dyn FnMut(usize) -> Result<Index<I>>,
}

/// The polarity of the link: the one the plan sets, else the one of the detection (a detection that took both polarities, 0, or none is read as
/// positive, like a form left at its default).
pub fn polarity_of(given: Option<f64>, recipe: &Recipe) -> i8 {
    match given {
        Some(v) => v.signum() as i8,
        None => recipe.detect.polarity.filter(|&p| p != 0).unwrap_or(1),
    }
}

/// The parent as the interpretation reads it (`series_parent::parent`): the SMILES or the neutral formula, the adduct of its products and the time.
pub fn parent_json(p: &LinkParent, adduct: &str, rt: f64) -> String {
    let mut o = Out::default();
    o.raw("{");
    if p.smiles.is_empty() {
        o.raw("\"neutral\":").str(p.formula);
    } else {
        o.raw("\"smiles\":").str(p.smiles);
    }
    o.raw(",\"adduct\":").str(adduct);
    o.raw(",\"rt\":").num(rt);
    if !p.profile.is_empty() {
        o.raw(",\"profile\":").str(p.profile);
    }
    o.raw("}");
    o.0
}

/// The m/z of the ion of the parent.
fn parent_mz(p: &LinkParent, adduct: &str) -> Result<f64> {
    let parent = series_parent::parent(&parent_json(p, adduct, 0.0))
        .map_err(|e| Error::new("error.interp.failed").with("detail", e))?;
    Ok(parent.mz)
}

#[path = "parent_check.rs"]
mod parent_check;
#[path = "parent_choice.rs"]
mod parent_choice;
#[cfg(test)]
fn parent_rt(table: &[u8], mz: f64, t0: &[usize]) -> Result<f64> {
    let roles = TpRoles {
        t0: t0.to_vec(),
        ..TpRoles::default()
    };
    parent_check::resolve(table, mz, None, &roles).map(|c| c.rt)
}

/// The default parameters of `tp.generate` under the polarity and resolution of the recipe.
pub fn base_params(r: &Recipe) -> HypoParams {
    HypoParams {
        polarity: r.detect.polarity.unwrap_or(1),
        nominal: r.align.ion.ppm < 0.0,
        ..HypoParams::default()
    }
}

/// The adduct the hypotheses of a registry were made as: `tp.generate` without families writes one for all, but the neutral products of a parent that is an ion
/// are not written as that ion (`[M]+`), so this one decides. `None` without hypotheses.
fn recorded_adduct(registry: &Value) -> Option<&'static str> {
    let names = || {
        let all = registry.get("hypotheses").map_or(&[][..], Value::arr);
        all.iter().filter_map(|h| h.get("adduct")?.str())
    };
    let bare = |n: &str| {
        mzlab_core::adduct_table::BARE_IONS
            .into_iter()
            .find(|b| *b == n)
    };
    names()
        .find_map(bare)
        .or_else(|| known_adduct(names().next()?))
}

/// `base` with what the registry itself records: the adduct, the log and cap of the generations and the formula filter. `None` for a filter that read its M+2/M from a
/// `raw-isotopes/1` record (the record is not in the registry, so no run here could make it again).
fn recorded_params(hypotheses: &str, base: &HypoParams) -> Option<HypoParams> {
    let v = parse(hypotheses.trim().as_bytes()).ok()?;
    let mut hp = base.clone();
    hp.adduct = recorded_adduct(&v);
    if let Some(g) = v.get("generations") {
        hp.generation_log = true;
        hp.max_per_generation = g.get("max_per_generation")?.f64()? as usize;
        hp.rule_network = g
            .get("rule_network")
            .and_then(|v| v.bool())
            .unwrap_or(false);
    }
    if let Some(f) = v.get("filter") {
        hp.formula_filter = true;
        hp.filter_steps = f.get("steps")?.f64()? as u8;
        hp.m2_tol = f.get("m2_tol")?.f64()?;
        if f.get("m2_source")?.str()? == "observed" {
            hp.m2_ref = Some(f.get("m2_ref")?.f64()?);
            if let Some(file) = f.get("m2_file") {
                hp.m2_obs = Some(M2Obs {
                    file: file.str()?.to_string(),
                    sigma: f.get("m2_sigma").and_then(Value::f64),
                });
            }
        } else if f.get("m2_file").is_some() {
            return None;
        }
    }
    Some(hp)
}

/// The parameters a run of `tp.generate` made `hypotheses` under: those it records, with the `max_steps` (not written) whose run gives its bytes, and the imported
/// compounds it holds (`imported_of`). The engine searches the hypotheses of the recipe (merged by nominal m/z at unit resolution): the registry has to be that
/// one or, as before the step read the files, the exact-mass one. `None` when no run gives it.
fn registry_params(
    rules: &[u8],
    p: &LinkParent,
    hypotheses: &str,
    recipe: &Recipe,
) -> Option<(HypoParams, Vec<Imported>)> {
    let unit = recipe.align.ion.ppm < 0.0;
    let hp = recorded_params(hypotheses, &base_params(recipe))?;
    let text = hypotheses.trim();
    let log = imported_block(text);
    let v = log.and_then(|_| parse(text.as_bytes()).ok());
    let same = |hp: &HypoParams| -> Option<Vec<Imported>> {
        let own = registry_of(rules, p.formula, p.structure, set(p), hp, &[]).ok()?;
        let (Some(v), Some(log)) = (&v, log) else {
            return (own.to_json() == text).then(Vec::new);
        };
        let imported = imported_of(v, &ways(&own));
        let with = registry_of(rules, p.formula, p.structure, set(p), hp, &imported).ok()?;
        (with.to_json_with(log) == text).then_some(imported)
    };
    [2u8, 3, 1, 4].into_iter().find_map(|max_steps| {
        let hp = HypoParams {
            max_steps,
            ..hp.clone()
        };
        let exact = HypoParams {
            nominal: false,
            ..hp.clone()
        };
        let found = same(&hp).or_else(|| unit.then(|| same(&exact)).flatten());
        found.map(|imported| (hp, imported))
    })
}

/// The `imported` block of a registry as `tp.generate` wrote it (`biot::log_json`), just before the hypotheses; its key cannot occur inside a string, whose
/// quotes are escaped. `None` for a registry made without a list.
fn imported_block(text: &str) -> Option<&str> {
    let start = text.find(",\"imported\":{")? + ",\"imported\":".len();
    let end = start + text[start..].find(",\"hypotheses\":[")?;
    Some(&text[start..end])
}

/// Every way to an ion of a registry, `FORMULA (LABEL)` as the alternatives write it: the leader and its alternatives.
fn ways(reg: &Registry) -> BTreeSet<String> {
    let lead = reg
        .hyps
        .iter()
        .map(|h| format!("{} ({})", h.formula, h.label));
    let alts = reg.hyps.iter().flat_map(|h| h.alternatives.iter().cloned());
    lead.chain(alts).collect()
}

/// The imported compounds of a registry, read back from it: the ways of its hypotheses of source `imported` that the run without lists does not give
/// (`rule_ways`), each with the provenance of its ion and, without a formula, the neutral mass of the ion. The caller checks that they give the registry again,
/// so a compound the formula filter dropped (not written, but counted) makes the registry refused rather than guessed.
fn imported_of(v: &Value, rule_ways: &BTreeSet<String>) -> Vec<Imported> {
    let mut out = Vec::new();
    for h in v.get("hypotheses").map_or(&[][..], Value::arr) {
        let s = |k: &str| h.get(k).and_then(Value::str).unwrap_or("").to_string();
        let sources = h.get("sources").map_or(&[][..], Value::arr);
        if !sources.iter().any(|x| x.str() == Some("imported")) {
            continue;
        }
        let alts = h.get("alternatives").map_or(&[][..], Value::arr);
        let alts = alts.iter().filter_map(Value::str).map(str::to_string);
        for way in std::iter::once(format!("{} ({})", s("formula"), s("label"))).chain(alts) {
            let Some((formula, name)) = way.split_once(" (") else {
                continue;
            };
            if rule_ways.contains(&way) {
                continue;
            }
            out.push(Imported {
                name: name.strip_suffix(')').unwrap_or(name).to_string(),
                formula: formula.to_string(),
                mass: h
                    .get("mass")
                    .and_then(Value::f64)
                    .filter(|_| formula.is_empty()),
                provenance: s("provenance"),
                smiles: s("smiles"),
            });
        }
    }
    out
}

/// The hypotheses, the search in the series and the proofs on `table` for the parent `p`; `hypotheses` has to be the `hypotheses/3` of `tp.generate` for this
/// parent in this polarity, with the bundled rules and the steps, cap, log, filter or imported compounds its own text records (`recorded_params`, `imported_of`). `min_score` is the lowest score of a product (`tp::score`; None: `tp::SCORE_MIN`). `given` is the polarity the plan sets, if it does, else the files' when the detection took both; the recipe takes the polarity that results. `lap(name)` is called after each phase.
#[allow(clippy::too_many_arguments)]
pub fn link_evidence<I: ReadAt>(
    rules: &[u8],
    p: &LinkParent,
    hypotheses: &str,
    table: &[u8],
    roles: &TpRoles,
    recipe: &mut Recipe,
    (given, min_score): (Option<f64>, Option<f64>),
    series_of: Series<I>,
    budget: &MemBudget,
    lap: &mut dyn FnMut(&str),
) -> Result<LinkRun> {
    roles.check()?;
    // a plan that does not write the polarity over a detection that took both: the files decide (`mzlab_feat::nature`, as `flow run`)
    let open = mzlab_feat::nature::open_polarity(
        recipe.detect.polarity,
        &mzlab_feat::nature::of_indexes(series_of.indexes),
    );
    let polarity = polarity_of(given.or(open.map(f64::from)), recipe);
    recipe.detect.polarity = Some(polarity);
    let (hp, imported) = registry_params(rules, p, hypotheses, recipe)
        .ok_or_else(|| Error::new("err.flow.link.hypotheses").with("parent", p.formula))?;
    let adduct = hp
        .adduct
        .unwrap_or(if polarity < 0 { "[M-H]-" } else { "[M+H]+" });
    let mz = parent_mz(p, adduct)?;
    let chosen = parent_check::resolve(table, mz, p.rt, roles)?;
    let rt = chosen.rt;
    let hypo = run::hypotheses_stored_with(
        series_of.indexes,
        series_of.peaks,
        rules,
        p.structure,
        p.formula,
        p.rt,
        set(p),
        &hp,
        &imported,
    )?;
    lap("hypotheses");
    // every run ranks the products: a plan that writes no `min_score` gets the value of the engine, the same in the site, the app and the CLI
    let ranking = run::Ranking {
        pieces: Structure::parse(p.structure)?.pieces,
        min_score: min_score.unwrap_or(mzlab_feat::tp::SCORE_MIN),
    };
    let ions = super::run_ions::family_ions(recipe, series_of.peaks, &mut *series_of.open, budget)?;
    let mut with_tp = Vec::new();
    run::evidence_sources_to(
        &mut Slice(table),
        table.len() as u64,
        &hypo,
        &roles.minutes,
        Some(roles),
        Some((mz, rt)),
        recipe,
        budget,
        Some(RowSources {
            stored: series_of.peaks_again,
            open: series_of.open,
            ranking: Some(&ranking),
            ions: ions.as_ref(),
        }),
        &mut with_tp,
    )?;
    lap("evidence");
    let main = parent_choice::products(&with_tp)?;
    let choice = parent_choice::of(&chosen, &main, |alt| {
        let mut out = Vec::new();
        run::evidence_sources_to(
            &mut Slice(table),
            table.len() as u64,
            &hypo,
            &roles.minutes,
            Some(roles),
            Some((mz, alt)),
            recipe,
            budget,
            Some(RowSources {
                stored: series_of.peaks_again,
                open: series_of.open,
                ranking: Some(&ranking),
                ions: ions.as_ref(),
            }),
            &mut out,
        )?;
        parent_choice::products(&out)
    })?;
    Ok(LinkRun {
        with_tp,
        registry: hypo.registry.to_json(),
        parent: parent_json(p, adduct, rt),
        polarity,
        infusion: roles.infusion.first().copied(),
        choice,
    })
}

/// BioTransformer by file exchange, one request `{"parent": TEXT}` or `{"read": CSV}` (`hypo::biot`): the first gives the SMILES line the tool takes (of a
/// parent file as `read_parent` reads it that holds a SMILES), the second the `imported/1` list of an output file, with the rows it left out.
pub fn biot_text(request: &str) -> Result<String> {
    let v = parse(request.as_bytes())?;
    if let Some(csv) = v.get("read").and_then(Value::str) {
        return Ok(biot::list_json(&biot::read_csv(csv)?));
    }
    let text = v.get("parent").and_then(Value::str).unwrap_or("");
    biot::export_input(&read_parent(text.as_bytes()).smiles)
}

#[cfg(test)]
#[path = "run_tp_tests.rs"]
mod tests;
