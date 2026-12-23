//! The other ions of each row for `table.match`: in "per family" mode a row stands for all the ions of a compound, and the one that names it (the reference) may not
//! be the ion of the library record (an ammonia loss, a lost sugar). Each such ion with an MS2 of its own becomes a query of the row, `ACCESSION=<row>@<m/z>:<role>`
//! (read back by `mzlab_lib::flowmatch::ion`). Isotope peaks and in-source fragments stay out: a library record at the mass of a fragment is another compound.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_feat::export::Ctx;
use mzlab_feat::export_ms;
use mzlab_feat::famrecord::role_name;
use mzlab_feat::ms2spec::{self, SpecOpts};
use mzlab_feat::table::Aligned;
use mzlab_feat::table::NO_FILE;
use mzlab_feat::table::{ROLE_ADDUCT, ROLE_DIMER, ROLE_M, ROLE_UNDETERMINED};

/// A table with one row per other ion: its m/z, with the cells and the times of the row it belongs to, and the tag of each.
fn ion_table(t: &Aligned) -> (Aligned, Vec<String>) {
    let mut out = Aligned::with_capacity(t.n_files, 0);
    let mut tags = Vec::new();
    for r in 0..t.len() {
        for m in t.members(r).skip(1) {
            let role = t.member_role[m];
            if !matches!(role, ROLE_M | ROLE_ADDUCT | ROLE_DIMER | ROLE_UNDETERMINED) {
                continue;
            }
            let cells = t.cell(r, 0)..t.cell(r, 0) + t.n_files;
            let mut q = t.meta.get(r);
            q.charge = 0;
            if q.ms2_file == NO_FILE {
                // the reference has no MS2: the file where the row is highest, as the detection of the ion does not say where its own MS2 are
                let top = |a: &usize, b: &usize| {
                    t.height[t.cell(r, *a)]
                        .total_cmp(&t.height[t.cell(r, *b)])
                        .then(b.cmp(a))
                };
                q.ms2_file = (0..t.n_files).max_by(top).map_or(NO_FILE, |k| k as u32);
            }
            out.mz.push(t.member_mz[m]);
            out.rt.push(f64::from(t.member_rt[m]));
            out.area.extend_from_slice(&t.area[cells.clone()]);
            out.height.extend_from_slice(&t.height[cells.clone()]);
            out.apex_rt.extend_from_slice(&t.apex_rt[cells.clone()]);
            out.width.extend_from_slice(&t.width[cells.clone()]);
            out.state.extend_from_slice(&t.state[cells]);
            out.meta.push(&q);
            tags.push(format!(
                "{}@{:.4}:{}",
                t.id(r),
                t.member_mz[m],
                role_name(role)
            ));
        }
    }
    (out, tags)
}

/// The MGF blocks of the other ions of the rows of `c`, without the `#` header; empty in "per ion" mode.
pub(super) fn mgf<R: ReadAt>(
    c: &Ctx,
    opts: &SpecOpts,
    blanks: &[usize],
    open: &mut impl FnMut(usize) -> Result<Index<R>>,
) -> Result<String> {
    if c.table.meta.len() != c.table.len() {
        return Ok(String::new());
    }
    let (table, tags) = ion_table(c.table);
    if tags.is_empty() {
        return Ok(String::new());
    }
    let c = Ctx {
        table: &table,
        ..*c
    };
    let (spectra, _) = ms2spec::spectra_with(&c, open, opts, blanks)?;
    let mut out = String::new();
    let mut rows = String::new();
    export_ms::rows_to(&c, &spectra, opts.unit, &mut |p| rows.push_str(p));
    for l in rows.lines() {
        if l.starts_with('#') {
            continue;
        }
        let tag = l
            .strip_prefix("ACCESSION=")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| tags.get(n - 1));
        match tag {
            Some(tag) => {
                out.push_str("ACCESSION=");
                out.push_str(tag);
            }
            None => out.push_str(l),
        }
        out.push('\n');
    }
    Ok(out)
}
