//! Look up an observed ion without changing the family or its quantitation.
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{Out, Value};
use mzlab_feat::famrecord::role_name;
use mzlab_feat::recipe::is_unit_text;
use mzlab_feat::store::read_table_from;
use mzlab_feat::table::Aligned;

const RT_WINDOW: f64 = 0.1;
pub const DEFAULT_PPM: f64 = 5.0;
/// The half window on a table of unit-resolution data, the one the Flow page searches with.
const UNIT_DA: f64 = 0.5;

/// The window (ppm of `mz`) of a search that names none: 5 ppm, or 0.5 Da on a table of unit-resolution data (its recipe says so).
pub fn default_ppm<R: ReadAt>(reader: &mut R, size: u64, mz: f64) -> f64 {
    let unit = read_table_from(reader, size)
        .is_ok_and(|(_, meta)| (meta.get("recipe").and_then(Value::str)).is_some_and(is_unit_text));
    if unit && mz > 0.0 {
        UNIT_DA / mz * 1e6
    } else {
        DEFAULT_PPM
    }
}

#[derive(Clone, Copy)]
pub struct Query {
    pub mz: f64,
    pub ppm: f64,
    pub rt: Option<f64>,
}

impl Query {
    pub fn valid(self) -> bool {
        self.mz.is_finite()
            && self.mz > 0.0
            && self.ppm.is_finite()
            && self.ppm > 0.0
            && self.rt.is_none_or(|v| v.is_finite() && v >= 0.0)
    }

    fn hit(self, mz: f64, rt: f64) -> bool {
        let tol = self.mz * (self.ppm / 1e6);
        (self.mz - tol..=self.mz + tol).contains(&mz)
            && self
                .rt
                .is_none_or(|v| (v - RT_WINDOW..=v + RT_WINDOW).contains(&rt))
    }
}

fn ion(o: &mut Out, q: Query, mz: f64, rt: f64, role: &str) {
    o.raw("{\"mz\":")
        .num(mz)
        .raw(",\"rt\":")
        .num(rt)
        .raw(",\"ppm\":")
        .num((mz - q.mz) / q.mz * 1e6)
        .raw(",\"role\":")
        .str(role)
        .raw("}");
}

fn rows(t: &Aligned, q: Query, o: &mut Out) {
    let mut comma = "";
    for r in 0..t.len() {
        let (mz, rt) = (t.mz[r], t.rt[r]);
        let main = q.hit(mz, rt);
        let mut members = t
            .members(r)
            .filter(|&i| q.hit(t.member_mz[i], f64::from(t.member_rt[i])))
            .peekable();
        if !main && members.peek().is_none() {
            continue;
        }
        o.raw(comma)
            .raw("{\"id\":")
            .int(i64::from(t.id(r)))
            .raw(",\"mz\":")
            .num(mz)
            .raw(",\"rt\":")
            .num(rt)
            .raw(",\"main_match\":")
            .raw(if main { "true" } else { "false" })
            .raw(",\"ions\":[");
        comma = ",";
        let mut sep = "";
        if main {
            let role = t
                .members(r)
                .next()
                .map_or("main", |i| role_name(t.member_role[i]));
            ion(o, q, mz, rt, role);
            sep = ",";
        }
        for i in members {
            // The reference ion is also the first member. Its stored RT is f32.
            if main
                && i == t.members(r).start
                && mz == t.member_mz[i]
                && rt as f32 == t.member_rt[i]
            {
                continue;
            }
            o.raw(sep);
            ion(
                o,
                q,
                t.member_mz[i],
                f64::from(t.member_rt[i]),
                role_name(t.member_role[i]),
            );
            sep = ",";
        }
        o.raw("]}");
    }
}

/// A CSV export has no family arrays. Do not present that as an exhaustive miss.
pub fn search<R: ReadAt>(reader: &mut R, size: u64, q: Query) -> Result<String> {
    if !q.valid() {
        return Err(Error::new("error.badView"));
    }
    let mut prefix = [0; 9];
    if size >= 9 {
        reader.read_at(0, &mut prefix)?;
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"row-mass/1\",\"mz\":")
        .num(q.mz)
        .raw(",\"ppm\":")
        .num(q.ppm)
        .raw(",\"rt\":")
        .opt(q.rt)
        .raw(",\"rt_half_window_min\":")
        .num(RT_WINDOW);
    if &prefix == b"id,mz,rt," || &prefix == b"id,mz,rt\n" {
        o.raw(",\"status\":\"members_unavailable\",\"message\":\"CSV has no family members. Open the original .mzfeat table to search ions.\",\"rows\":[]}");
    } else {
        let (t, _) = read_table_from(reader, size)?;
        o.raw(",\"status\":\"complete\",\"rows\":[");
        let offsets = &t.member_start;
        let n = t.member_mz.len();
        if t.rt.len() != t.len()
            || n != t.member_rt.len()
            || n != t.member_role.len()
            || (offsets.is_empty() && n != 0)
            || (!offsets.is_empty()
                && (offsets.len() != t.len() + 1
                    || offsets[0] != 0
                    || offsets[t.len()] as usize != n
                    || !offsets.is_sorted()))
        {
            return Err(Error::new("error.badView"));
        }
        rows(&t, q, &mut o);
        o.raw("]}");
    }
    Ok(o.0)
}
