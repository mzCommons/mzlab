//! The feature table the MS2 steps read (`spectra.ms2`, `formula.ms1`, `screen.pfas`): the CSV "full" or a `.mzfeat`, both with the same cells. The other ions of a
//! row of families come only with the `.mzfeat`.

use crate::famrecord::role_name;
use crate::flow_ms2::stem;
use crate::table::{ROLE_ADDUCT, ROLE_DIMER, ROLE_M, ROLE_UNDETERMINED};
use mzlab_core::error::{Error, Result};

/// The feature table as the CSV "full": header and rows; the area columns are `datafile:NAME:area`.
pub struct Table {
    pub id: usize,
    pub mz: usize,
    pub rt: usize,
    /// The columns of the edges of the peak (`rt_range:min`, `rt_range:max`), when the table has them.
    pub edges: Option<(usize, usize)>,
    pub charge: Option<usize>,
    pub areas: Vec<(String, usize)>,
    pub rows: Vec<Vec<String>>,
    /// The other ions of the rows of a `.mzfeat` that stands for families, in row order.
    pub ions: Vec<RowIon>,
}

/// An ion of the compound of a row that is not the one the row is named by.
pub struct RowIon {
    /// Position in `Table::rows`.
    pub row: usize,
    pub mz: f64,
    /// The query id of its spectrum, `<row id>@<m/z>:<role>:<m/z of the row>` (read back by `mzlab_lib::flowmatch::ion`).
    pub tag: String,
}

/// Whether the MS2 of an ion with this role can name its row. Isotope peaks and in-source fragments cannot: a library record at the mass of a fragment is
/// another compound.
pub fn names_row(role: u8) -> bool {
    matches!(role, ROLE_M | ROLE_ADDUCT | ROLE_DIMER | ROLE_UNDETERMINED)
}

/// The other ions of row `r` that can name it, with their position among the members and their tag.
pub fn row_ions(t: &crate::table::Aligned, r: usize) -> impl Iterator<Item = (usize, String)> + '_ {
    let ions = t
        .members(r)
        .skip(1)
        .filter(|&m| names_row(t.member_role[m]));
    ions.map(move |m| {
        let role = role_name(t.member_role[m]);
        (m, format!("{}@{:.4}:{role}", t.id(r), t.member_mz[m]))
    })
}

/// The table of a `.mzfeat` as `Table`, with the cells the CSV "full" of `export.table_csv` writes (same digits), so both wirings give the same rows. The sample of a
/// column is the stem of the input name the table records; a table that records none has no named area, and the files are then matched by position.
fn from_mzfeat(bytes: &[u8]) -> Result<Table> {
    use crate::export::{area_text, fix};
    let (t, meta) = crate::store_read::read_table(bytes)?;
    let names = crate::store_read::input_names(&meta);
    let areas = (0..t.n_files)
        .map(|k| {
            (
                names.get(k).map_or(String::new(), |n| stem(n).to_string()),
                6 + k,
            )
        })
        .collect();
    let edge = |v: &[f32], r: usize| {
        let x = v.get(r).copied().filter(|x| x.is_finite());
        x.map_or(String::new(), |x| fix(f64::from(x), 4))
    };
    let rows = (0..t.len())
        .map(|r| {
            let mut row = vec![
                t.id(r).to_string(),
                fix(t.mz[r], 5),
                fix(t.rt[r], 4),
                edge(&t.meta.rt_lo, r),
                edge(&t.meta.rt_hi, r),
                t.meta.charge.get(r).map_or(String::new(), i8::to_string),
            ];
            row.extend((0..t.n_files).map(|k| area_text(crate::norm::measured(&t, r, k))));
            row
        })
        .collect();
    let ions = (0..t.len())
        .flat_map(|row| row_ions(&t, row).map(move |(m, tag)| (row, m, tag)))
        .map(|(row, m, tag)| RowIon {
            row,
            mz: t.member_mz[m],
            tag: format!("{tag}:{:.4}", t.mz[row]),
        })
        .collect();
    Ok(Table {
        ions,
        id: 0,
        mz: 1,
        rt: 2,
        edges: Some((3, 4)),
        charge: Some(5),
        areas,
        rows,
    })
}

pub fn read_table(bytes: &[u8]) -> Result<Table> {
    if bytes.starts_with(b"MZFEAT") {
        return from_mzfeat(bytes);
    }
    let text = mzlab_core::csv_safe::decoded(bytes);
    let text = mzlab_core::csv_safe::sheet(&text);
    let mut lines = mzlab_core::csv_safe::records(&text)
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(_, l)| crate::lists::csv::split(l, ','));
    let head = lines.next().unwrap_or_default();
    let col = |n: &str| {
        head.iter()
            .position(|h| h.eq_ignore_ascii_case(n))
            .ok_or_else(|| Error::new("err.flow.formula.table").with("column", n))
    };
    let areas = head
        .iter()
        .enumerate()
        .filter_map(|(k, h)| {
            h.strip_prefix("datafile:")?
                .strip_suffix(":area")
                .map(|n| (n.to_string(), k))
        })
        .collect();
    Ok(Table {
        id: col("id")?,
        mz: col("mz")?,
        rt: col("rt")?,
        edges: col("rt_range:min").ok().zip(col("rt_range:max").ok()),
        charge: col("charge").ok(),
        areas,
        rows: lines.collect(),
        ions: Vec::new(),
    })
}
