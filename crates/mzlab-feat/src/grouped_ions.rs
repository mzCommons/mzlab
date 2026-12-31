//! The ions that the table groups under a row, listed for the parent and the products (`tp/2` key `ions`). A row of a table "per family" holds an ion, its
//! isotopologues, adducts and in-source fragments, but only the cells of its reference ion; the area of each member is read from the table of the same
//! files "per ion". The ion that stands for the row is the reference ion (the parent that is a member of its row: the ion at `parent_mz`). Nothing here
//! enters a score, a status or an order.

use mzlab_core::adduct_table::{ion_terms, names};

use crate::aligned::Aligned;
use crate::axis::half;
use crate::sortc::SortC;
use crate::table::ROLE_ADDUCT;
use crate::tp::{TpBlock, ST_PARENT, ST_TP};
use crate::tp_block::GroupedIon;

#[cfg(test)]
#[path = "grouped_ions_tests.rs"]
mod grouped_ions_tests;

/// The error of the m/z difference that names an adduct pair, ppm.
const ADDUCT_PPM: f64 = 5.0;

/// Singly charged adducts of the polarity with the signed mass each adds to the neutral mass, most frequent first.
fn catalogue(polarity: i8) -> Vec<(&'static str, f64)> {
    names()
        .filter_map(|n| {
            let (k, shift, z) = ion_terms(n)?;
            (k == 1 && z == polarity.signum()).then_some((n, shift))
        })
        .collect()
}

/// The adducts that explain `mz` as an ion of the same molecule as `reference`: (adduct of the reference, adduct of `mz`).
fn pair(
    reference: f64,
    mz: f64,
    adducts: &[(&'static str, f64)],
) -> Option<(&'static str, &'static str)> {
    let tol = half(mz, ADDUCT_PPM);
    adducts.iter().find_map(|&(a, sa)| {
        let neutral = reference - sa;
        if neutral < 1.0 {
            return None;
        }
        adducts
            .iter()
            .find(|&&(b, sb)| a != b && (neutral + sb - mz).abs() <= tol)
            .map(|&(b, _)| (a, b))
    })
}

/// The rows of a table in m/z order, to find the ion of a member by binary search.
fn by_mz(t: &Aligned) -> Vec<(f64, u32)> {
    let mut v: Vec<(f64, u32)> =
        t.mz.iter()
            .enumerate()
            .filter(|e| !e.1.is_nan())
            .map(|(i, &m)| (m, i as u32))
            .collect();
    v.sortc_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// The largest area, over the files, of the row of `ions` nearest in RT to the member (m/z within `ppm`, RT within `rt_tol` minutes).
fn area_of(
    ions: &Aligned,
    sorted: &[(f64, u32)],
    (mz, rt): (f64, f64),
    (ppm, rt_tol): (f64, f64),
) -> Option<f64> {
    let tol = half(mz, ppm);
    let from = sorted.partition_point(|e| e.0 < mz - tol);
    let near = sorted[from..]
        .iter()
        .take_while(|e| e.0 <= mz + tol)
        .map(|e| e.1 as usize)
        .filter(|&j| (ions.rt[j] - rt).abs() <= rt_tol)
        .min_by(|&a, &b| {
            (ions.rt[a] - rt)
                .abs()
                .total_cmp(&(ions.rt[b] - rt).abs())
                .then(a.cmp(&b))
        })?;
    let area = ions.largest(near, 0..ions.n_files);
    (area > 0.0).then_some(area)
}

use mzlab_core::json::{Out, Value};

/// The ions grouped under the rows that have more than one.
pub(crate) fn ions_json(j: &mut Out, rows: &[(u32, Vec<crate::tp_block::GroupedIon>)]) {
    if rows.is_empty() {
        return;
    }
    j.raw(",\"ions\":[");
    for (i, (row, list)) in rows.iter().enumerate() {
        j.raw(if i > 0 { ",{\"row\":" } else { "{\"row\":" })
            .int(i64::from(*row) + 1)
            .raw(",\"list\":");
        grouped_json(j, list);
        j.raw("}");
    }
    j.raw("]");
}

/// One list of grouped ions: `[{mz, rt, role, adduct?, area?, main}]`, the same in `tp/2` and in the nodes of `rete/1`.
pub(crate) fn grouped_json(j: &mut Out, list: &[crate::tp_block::GroupedIon]) {
    j.raw("[");
    for (k, x) in list.iter().enumerate() {
        j.raw(if k > 0 { ",{\"mz\":" } else { "{\"mz\":" })
            .num(mzlab_core::json::round(x.mz, 5))
            .raw(",\"rt\":")
            .num(mzlab_core::json::round(f64::from(x.rt), 3))
            .raw(",\"role\":")
            .str(crate::table::role_name(x.role));
        if let Some(a) = &x.adduct {
            j.raw(",\"adduct\":").str(a);
        }
        if let Some(a) = x.area {
            j.raw(",\"area\":").num(mzlab_core::json::round(a, 1));
        }
        j.raw(",\"main\":")
            .raw(if x.main { "true" } else { "false" })
            .raw("}");
    }
    j.raw("]");
}

/// The role a name of `role_name` stands for.
fn role_of_name(name: &str) -> u8 {
    use crate::table::*;
    [
        ROLE_M,
        ROLE_ISOTOPE,
        ROLE_ADDUCT,
        ROLE_ISF,
        ROLE_DIMER,
        ROLE_UNDETERMINED,
    ]
    .into_iter()
    .find(|&r| role_name(r) == name)
    .unwrap_or(ROLE_NONE)
}

fn grouped_from(a: &[Value]) -> Vec<crate::tp_block::GroupedIon> {
    a.iter()
        .map(|x| crate::tp_block::GroupedIon {
            mz: x.get("mz").and_then(Value::f64).unwrap_or(0.0),
            rt: x.get("rt").and_then(Value::f64).unwrap_or(0.0) as f32,
            role: role_of_name(x.get("role").and_then(Value::str).unwrap_or("")),
            adduct: x.get("adduct").and_then(Value::str).map(str::to_string),
            area: x.get("area").and_then(Value::f64),
            main: x.get("main").and_then(Value::bool).unwrap_or(false),
        })
        .collect()
}

/// The grouped ions of the meta, by row (from 0).
pub(crate) fn ions_from(v: &Value) -> Vec<(u32, Vec<crate::tp_block::GroupedIon>)> {
    let rows = v.get("ions").map(Value::arr).unwrap_or_default();
    rows.iter()
        .map(|x| {
            let row = x.get("row").and_then(Value::f64).unwrap_or(0.0) as u32;
            let list = x.get("list").map(Value::arr).unwrap_or_default();
            (row.wrapping_sub(1), grouped_from(list))
        })
        .collect()
}

/// The adduct of the plain ion of the polarity.
fn plain(polarity: i8) -> &'static str {
    if polarity < 0 {
        "[M-H]-"
    } else {
        "[M+H]+"
    }
}

/// The table with one row per ion and its rows sorted by m/z, when there is one.
type PerIon<'a> = (Option<&'a Aligned>, Option<&'a [(f64, u32)]>);

impl TpBlock {
    /// The adduct row `r` was read as (`Ranked::adduct`), the plain ion when it was not read as another one.
    fn adduct_of(&self, r: usize, polarity: i8) -> String {
        let read = self.fit_of(r).first().and_then(|c| c.ranked.as_ref());
        read.and_then(|k| k.adduct.clone())
            .unwrap_or_else(|| plain(polarity).to_string())
    }

    /// The rows that `tp::score` joined into row `r` (one compound seen under several adducts) as ions of it, with the area of their own row.
    fn joined_ions(&self, aligned: &Aligned, r: usize, polarity: i8) -> Vec<GroupedIon> {
        let area = |d: usize| Some(aligned.largest(d, 0..aligned.n_files)).filter(|a| *a > 0.0);
        self.joins
            .iter()
            .filter(|j| j.1 as usize == r)
            .map(|j| j.0 as usize)
            .map(|d| GroupedIon {
                mz: aligned.mz[d],
                rt: aligned.rt[d] as f32,
                role: ROLE_ADDUCT,
                adduct: Some(self.adduct_of(d, polarity)),
                area: area(d),
                main: false,
            })
            .collect()
    }

    /// Records the ions grouped under the parent and under every accepted product whose row holds more than one ion: the members of its family and the
    /// rows joined into it as other adducts. `per_ion` is the table of the same files with one row per ion (None without one: then only the reference ion
    /// has an area). A member is found in it by `(ppm, rt_tol)`.
    pub fn add_grouped_ions(
        &mut self,
        aligned: &Aligned,
        per_ion: Option<&Aligned>,
        polarity: i8,
        match_by: (f64, f64),
    ) {
        self.ions.clear();
        let joined = std::mem::take(&mut self.joins);
        if self.status.len() != aligned.len() {
            return;
        }
        self.joins = joined;
        let adducts = catalogue(polarity);
        let sorted = per_ion.map(by_mz);
        for r in 0..aligned.len() {
            let parent = self.status[r] == ST_PARENT && r == self.parent_row as usize;
            if self.status[r] != ST_TP && !parent {
                continue;
            }
            let extra = self.joined_ions(aligned, r, polarity);
            let mut list =
                self.family_ions(aligned, r, parent, (per_ion, sorted.as_deref()), match_by);
            if list.is_empty() && !extra.is_empty() {
                list.push(own_ion(aligned, r));
            }
            if list.is_empty() || list.len() + extra.len() < 2 {
                continue;
            }
            if !extra.is_empty() && list[0].adduct.is_none() {
                list[0].adduct = Some(self.adduct_of(r, polarity));
            }
            name_adducts(&mut list, &adducts);
            list.extend(extra);
            self.ions.push((r as u32, list));
        }
        self.joins.clear();
    }

    /// The members of the family of row `r` as ions (empty when it has fewer than two), the reference ion first.
    fn family_ions(
        &self,
        aligned: &Aligned,
        r: usize,
        parent: bool,
        (per_ion, sorted): PerIon,
        match_by: (f64, f64),
    ) -> Vec<GroupedIon> {
        let members = aligned.members(r);
        if members.len() < 2 {
            return Vec::new();
        }
        let first = members.start;
        let main = match self.parent_mz.filter(|_| parent) {
            Some(mz) => members
                .clone()
                .find(|&k| (aligned.member_mz[k] - mz).abs() <= mz * 1e-6)
                .unwrap_or(first),
            None => first,
        };
        members
            .map(|k| {
                let (mz, rt) = (aligned.member_mz[k], aligned.member_rt[k]);
                let area = if k == first {
                    own_ion(aligned, r).area
                } else {
                    per_ion
                        .zip(sorted)
                        .and_then(|(t, s)| area_of(t, s, (mz, f64::from(rt)), match_by))
                };
                GroupedIon {
                    mz,
                    rt,
                    role: aligned.member_role[k],
                    adduct: None,
                    area,
                    main: k == main,
                }
            })
            .collect()
    }
}

/// The reference ion of row `r`: its m/z and RT and the largest area of the row.
fn own_ion(aligned: &Aligned, r: usize) -> GroupedIon {
    let area = aligned.largest(r, 0..aligned.n_files);
    GroupedIon {
        mz: aligned.mz[r],
        rt: aligned.rt[r] as f32,
        role: crate::table::ROLE_M,
        adduct: None,
        area: (area > 0.0).then_some(area),
        main: true,
    }
}

/// Names the adduct of each ion of role adduct from its m/z step to the reference ion (the first); the reference ion takes the name it is read against.
fn name_adducts(list: &mut [GroupedIon], adducts: &[(&'static str, f64)]) {
    let reference = list[0].mz;
    for i in 1..list.len() {
        if list[i].role != ROLE_ADDUCT || list[i].adduct.is_some() {
            continue;
        }
        if let Some((a, b)) = pair(reference, list[i].mz, adducts) {
            list[i].adduct = Some(b.to_string());
            list[0].adduct.get_or_insert_with(|| a.to_string());
        }
    }
}
