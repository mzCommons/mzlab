//! `table.halogen@1`: rows of an aligned high-resolution table that carry chlorine or bromine (the M+2, M+4, M+6 rows at the 37Cl/81Br step with the
//! intensity ratios of the isotope pattern) and the homologous series that differ by CH2, CF2 or any other unit (mass step within ppm, retention time rising).
//! Candidates with their numbers, never identifications: no row is merged, removed or named. Text: `halogen/1` (`text.rs`).

mod cluster;
mod series;
mod text;

use crate::aligned::Aligned;
use crate::store::read_table;
use mzlab_core::error::Result;
use mzlab_core::json::Value;
use mzlab_core::kendrick::{common_units, unit_of, units, Unit, ALL, MAX_CHARGE};

pub use cluster::{find_groups, pattern, Group};
pub use series::{find_series, Series};
pub use text::to_json;

/// Mean mass step of one 37Cl/35Cl (1.99705 Da) or 81Br/79Br (1.99795 Da) substitution; the two differ by under 1 mDa.
pub const STEP: f64 = 1.9975;
/// The exact steps: 37Cl - 35Cl and 81Br - 79Br.
pub const CL_STEP: f64 = 1.99705;
pub const BR_STEP: f64 = 1.997953;
/// Half the gap of the two steps, added to the ppm window of the isotope rows.
pub const STEP_SLACK: f64 = 0.0005;

/// The parameters of the step (descriptor `steps::halogen`).
#[derive(Debug, Clone)]
pub struct Params {
    pub halogens: bool,
    pub series: Units,
    pub ppm: f64,
    pub rt_tol: f64,
    pub min_corr: f64,
    pub min_corr_samples: usize,
    pub ratio_tol: f64,
    pub max_cl: usize,
    pub max_br: usize,
    pub max_charge: usize,
    pub miss_ratio: f64,
    pub rt_min_step: f64,
    pub rt_max_step: f64,
    pub min_members: usize,
    /// Members that may be missing between two rows of a series.
    pub max_missing: usize,
    /// Charge of the ions of the series: the m/z step is unit/charge.
    pub series_charge: usize,
}

impl Params {
    /// Whether the report names the two parameters above: a run on CH2 and CF2 with none of them keeps its text.
    pub fn names_series_rules(&self) -> bool {
        !self.series.is_plain() || self.max_missing > 0 || self.series_charge > 1
    }
}

/// Which series units are searched.
#[derive(Debug, Clone, PartialEq)]
pub enum Units {
    /// CH2 and CF2.
    Both,
    /// Every common unit.
    All,
    One(Unit),
    Off,
}

impl Units {
    fn of(s: &str) -> Result<Units> {
        Ok(match s {
            "both" => Units::Both,
            "off" => Units::Off,
            ALL => Units::All,
            _ => Units::One(unit_of(s)?),
        })
    }

    pub fn name(&self) -> &str {
        match self {
            Units::Both => "both",
            Units::All => ALL,
            Units::One(u) => &u.id,
            Units::Off => "off",
        }
    }

    /// CH2, CF2, both or none: the units whose series have no missing member unless asked.
    fn is_plain(&self) -> bool {
        matches!(self.name(), "both" | "CH2" | "CF2" | "off")
    }

    fn list(&self) -> Vec<Unit> {
        match self {
            Units::Both => {
                let [cf2, _, _, ch2] = units();
                vec![ch2, cf2]
            }
            Units::All => common_units(),
            Units::One(u) => vec![u.clone()],
            Units::Off => Vec::new(),
        }
    }
}

fn num(params: &[(String, Value)], k: &str, d: f64) -> f64 {
    let found = params.iter().find(|(n, _)| n == k);
    found.and_then(|(_, v)| v.f64()).unwrap_or(d)
}

/// The parameters from the canonical parameters of the plan; a `series` that is no unit is `err.stat.kmd.unit`.
pub fn params_of(params: &[(String, Value)]) -> Result<Params> {
    let s = params.iter().find(|(n, _)| n == "series");
    let s = s.and_then(|(_, v)| v.str()).unwrap_or("both");
    let series = Units::of(s)?;
    let missing = if series.is_plain() { 0.0 } else { 1.0 };
    Ok(Params {
        halogens: !matches!(
            params
                .iter()
                .find(|(n, _)| n == "groups")
                .and_then(|(_, v)| v.bool()),
            Some(false)
        ),
        series,
        ppm: num(params, "ppm", 5.0).max(0.0),
        rt_tol: num(params, "rt_tol", 0.1).max(0.0),
        min_corr: num(params, "min_corr", 0.7),
        min_corr_samples: num(params, "min_corr_samples", 3.0).max(2.0) as usize,
        ratio_tol: num(params, "ratio_tol", 0.3).max(0.0),
        max_cl: num(params, "max_cl", 6.0).max(0.0) as usize,
        max_br: num(params, "max_br", 4.0).max(0.0) as usize,
        max_charge: num(params, "max_charge", 1.0).clamp(1.0, 4.0) as usize,
        miss_ratio: num(params, "miss_ratio", 0.2).max(0.0),
        rt_min_step: num(params, "rt_min_step", 0.02).max(0.0),
        rt_max_step: num(params, "rt_max_step", 3.0).max(0.0),
        min_members: num(params, "min_members", 3.0).max(2.0) as usize,
        max_missing: num(params, "max_missing", missing).clamp(0.0, 3.0) as usize,
        series_charge: num(params, "series_charge", 1.0).clamp(1.0, MAX_CHARGE) as usize,
    })
}

/// Everything found: the groups and the rejected pairs of the halogen search, and the series.
#[derive(Debug, Default)]
pub struct Found {
    pub groups: Vec<Group>,
    pub rejected: Vec<cluster::Reject>,
    pub rejected_total: usize,
    pub series: Vec<Series>,
    pub short_chains: usize,
    /// Series left out because all their rows are in a longer series of another unit.
    pub contained: usize,
}

/// The `halogen/1` text of the `.mzfeat` bytes `table` under the parameters of the plan: what `flow run` and the `flowtab` `.wasm` both call.
pub fn halogen_text(params: &[(String, Value)], table: &[u8]) -> Result<String> {
    let (t, _) = read_table(table)?;
    let p = params_of(params)?;
    let f = find(&t, &p);
    Ok(to_json(&t, &p, &f))
}

/// The halogen groups and the homologous series of `t`.
pub fn find(t: &Aligned, p: &Params) -> Found {
    let mut f = Found::default();
    if p.halogens {
        let c = find_groups(t, p);
        f.groups = c.groups;
        f.rejected = c.rejected;
        f.rejected_total = c.rejected_total;
    }
    if p.series != Units::Off {
        (f.series, f.short_chains, f.contained) = find_series(t, p);
    }
    f
}
