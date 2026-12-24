//! What the page knows of the structure of the parent, as the JSON of `grafo/1` (`chem::graph::analyse_json`, which runs in its own `.wasm`) with an optional
//! `"profile"`: `{"profile":"photocatalysis","formula":"C13H24N4O3S","groups":[..],"fragments":[..],"pieces":[[..],[..],[..]]}`. Other keys are ignored; empty text = nothing known.

use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};

use super::HypoParams;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Structure {
    /// Profile of the rules (`None` = the default of the file).
    pub profile: Option<String>,
    /// Formula of the structure: it must be the formula of the parent.
    pub formula: Option<String>,
    /// Functional groups; `None` = the structure is not known.
    pub groups: Option<Vec<String>>,
    pub fragments: Vec<String>,
    /// The formulas of the pieces left by 0, 1 and 2 bond cuts (`chem::graph::Mol::pieces`); empty when the structure is not known.
    pub pieces: Vec<Vec<String>>,
    /// Net charge of the structure: a parent that is already an ion gets no adduct.
    pub charge: i64,
}

fn strings(v: Option<&Value>) -> Option<Vec<String>> {
    v.map(|a| {
        a.arr()
            .iter()
            .filter_map(|x| x.str().map(String::from))
            .collect()
    })
}

impl Structure {
    pub fn parse(text: &str) -> Result<Structure> {
        if text.trim().is_empty() {
            return Ok(Structure::default());
        }
        let v = json::parse(text.as_bytes()).map_err(|_| Error::new("error.hypo.structure"))?;
        let s = |k: &str| {
            v.get(k)
                .and_then(Value::str)
                .filter(|x| !x.is_empty())
                .map(String::from)
        };
        Ok(Structure {
            profile: s("profile"),
            formula: s("formula"),
            groups: strings(v.get("groups")),
            // fixed size: the fragment list of one rule, empty when absent
            fragments: strings(v.get("fragments")).unwrap_or_default(),
            pieces: (v.get("pieces").map_or(&[][..], Value::arr).iter())
                .map(|k| strings(Some(k)).unwrap_or_default())
                .collect(),
            charge: v.get("charge").and_then(Value::f64).unwrap_or(0.0) as i64,
        })
    }

    /// The parameters for this parent: those given for a neutral molecule, the ion itself (`[M]+`, `[M]-`) for one with a charge. Refused when the ion cannot be
    /// searched as asked: more than one charge, the other polarity, or an adduct on top of the charge.
    pub fn ion_params(&self, p: &HypoParams) -> Result<HypoParams> {
        if self.charge == 0 {
            return Ok(p.clone());
        }
        let own = mzlab_core::adduct_table::BARE_IONS[usize::from(self.charge < 0)];
        let sign = self.charge * i64::from(p.polarity.signum());
        if sign != 1 || p.adduct.is_some_and(|a| a != own) {
            return Err(
                Error::new("error.hypo.charge").with("charge", format!("{:+}", self.charge))
            );
        }
        Ok(HypoParams {
            adduct: Some(own),
            ..p.clone()
        })
    }

    /// The structure has to be the parent: another formula is refused with both.
    pub fn check_parent(&self, parent: &str) -> Result<()> {
        let Some(f) = &self.formula else {
            return Ok(());
        };
        let norm = |t: &str| elements::parse_formula(t).map(|x| elements::fmt(&x));
        let (a, b) = (norm(f)?, norm(parent)?);
        if a != b {
            return Err(Error::new("error.hypo.structureMismatch")
                .with("structure", a)
                .with("parent", b));
        }
        Ok(())
    }
}
