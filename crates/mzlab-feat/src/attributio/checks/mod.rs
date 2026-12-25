// Ported from Attributio chem/checks.py.
//! Coherence of the annotations against the chemical registry (warnings only; nothing here changes a count). Every check returns `Finding`s: check, severity,
//! campaign, identity, InChIKey first block, detail, value. The registry, the members and the evidence are typed rows given by the caller (`Context`); the
//! detail texts are those of Attributio. Not ported: the checks `categories` and `toxicity` (PubChemLite categories, toxicity records).

use std::collections::HashMap;

use super::annotate::types::Feature;
use super::rt_logp::{FitInput, Fitted};

pub const CHECK_NAME_INCHIKEY: &str = "name_inchikey";
pub const WARNING: &str = "warning";
pub const INFO: &str = "info";

/// The value column of a finding.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Num(f64),
    Int(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub check: &'static str,
    pub severity: &'static str,
    pub campaign: String,
    pub identity: String,
    pub inchikey_first_block: String,
    pub detail: String,
    pub value: Value,
}

fn finding(
    check: &'static str,
    severity: &'static str,
    campaign: &str,
    identity: &str,
    block: &str,
    detail: String,
    value: Value,
) -> Finding {
    Finding {
        check,
        severity,
        campaign: campaign.to_string(),
        identity: identity.to_string(),
        inchikey_first_block: block.to_string(),
        detail,
        value,
    }
}

/// Lowercase ASCII letters and digits only, a trailing qualifier `(...)` removed.
pub fn norm_name(s: &str) -> String {
    let s = strip_qualifier(s);
    s.chars()
        .flat_map(fold_char)
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// Removes `\s*\([^()]*\)\s*$`.
fn strip_qualifier(s: &str) -> &str {
    let t = s.trim_end();
    if !t.ends_with(')') {
        return s;
    }
    let Some(open) = t.rfind('(') else { return s };
    if t[open + 1..t.len() - 1].contains(['(', ')']) {
        return s;
    }
    t[..open].trim_end()
}

/// The ASCII letter a Latin character decomposes to (NFKD then ASCII), lowercased; characters with no ASCII form give nothing.
fn fold_char(c: char) -> Vec<char> {
    if c.is_ascii() {
        return vec![c.to_ascii_lowercase()];
    }
    let base = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å'
        | 'Ā' | 'Ă' | 'Ą' => 'a',
        'ç' | 'ć' | 'č' | 'Ç' | 'Ć' | 'Č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' | 'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ė' | 'Ę'
        | 'Ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' => 'i',
        'ñ' | 'ń' | 'ň' | 'Ñ' | 'Ń' | 'Ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ő' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ō' | 'Ő' => {
            'o'
        }
        'š' | 'ś' | 'ş' | 'Š' | 'Ś' | 'Ş' => 's',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ů' | 'Ű' => {
            'u'
        }
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
        'ž' | 'ź' | 'ż' | 'Ž' | 'Ź' | 'Ż' => 'z',
        _ => return Vec::new(),
    };
    vec![base]
}

/// A compound of the registry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Compound {
    pub first_block: String,
    pub formula: String,
    pub monoisotopic_mass: Option<f64>,
    pub xlogp: Option<f64>,
    pub xlogp_source: String,
    pub pubchem_cid: String,
    pub pubchem_title: String,
}

/// An identity of a campaign with the structure the registry resolved for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub campaign: String,
    pub name: String,
    pub first_block: Option<String>,
    pub ik_basis: String,
    pub name_sources: String,
    pub best_level: i64,
    pub n_features: i64,
    pub group: String,
}

/// One feature annotated with an identity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evidence {
    pub campaign: String,
    pub identity: String,
    pub pol: String,
    pub id: i64,
    pub mz: f64,
    pub rt: Option<f64>,
    pub adduct: Option<String>,
    pub level: i64,
    pub name_block: Option<String>,
    pub loader_block: Option<String>,
    pub name_source: String,
    pub loader_source: String,
    pub source_name: Option<String>,
}

/// The PubChem record of a CID.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pubchem {
    pub cid: String,
    pub title: String,
    pub synonyms: String,
}

/// A library entry of the annotation export with its structure checked against its own precursor.
#[derive(Clone, Debug, PartialEq)]
pub struct MzlibCheck {
    pub pol: String,
    pub name: String,
    pub inchi_key: Option<String>,
    pub mol_formula: String,
    pub structure_ppm: f64,
    pub structure_ok: Option<bool>,
}

/// Everything the checks read.
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub compounds: HashMap<String, Compound>,
    /// Identity members only.
    pub members: Vec<Member>,
    pub evidence: Vec<Evidence>,
    pub pubchem: Vec<Pubchem>,
    pub campaigns: Vec<String>,
    pub mass_tol: HashMap<String, f64>,
    pub fits: HashMap<String, Vec<Fitted>>,
    pub mzlib: Vec<(String, Vec<MzlibCheck>)>,
}

impl Context {
    fn compound(&self, block: Option<&str>) -> Option<&Compound> {
        self.compounds.get(block?)
    }

    /// Registry block of one evidence row: its name structure, else the block of its single identity member.
    pub fn block_of(&self, e: &Evidence) -> Option<String> {
        if let Some(b) = &e.name_block {
            return Some(b.clone());
        }
        let blocks: Vec<&String> = self
            .members
            .iter()
            .filter(|m| m.campaign == e.campaign && m.name == e.identity)
            .filter_map(|m| m.first_block.as_ref())
            .collect();
        (blocks.len() == 1).then(|| blocks[0].clone())
    }
}

mod names;
pub use names::check_names;

/// Level 3 features whose level comes from CSI:FingerID, as the input of the isotonic fit.
pub fn csi_level3(feats: &[Feature]) -> Vec<FitInput> {
    feats
        .iter()
        .filter(|f| f.level == 3 && f.level_basis == "CSI:FingerID")
        .map(|f| FitInput {
            pol: f.pol.clone(),
            id: f.id,
            xlogp: f.csi.xlogp,
            rt: f.rt,
        })
        .collect()
}
