//! Readers of the tables of other programs, in Rust: mzMine (full table, annotations, FBMN quant + IIN edges), the MGF of FBMN, MS-DIAL (alignment), mzTab-M 2.0 and
//! GNPS2 (library matches and network). They recognise the columns by NAME and give ONE model of the features (`model::Table`), the same one the page
//! has always read: `join::build` takes the files of a table and returns it. The rules are those of Attributio 1.12.0 (readers/mzmine.py, gnps.py, ms2.py).

mod chem;
mod delim;
pub mod flow;
mod gnps;
mod join;
pub mod lipid_amounts;
mod lipid_standards;
pub(crate) mod lipid_structure;
mod lipids;
mod loss;
mod mgf;
mod model;
mod msdial;
mod mzmine;
mod mztab;
mod mztab_text;

pub use chem::{check_structure, clean_name, formula_mass, is_propagated, norm_adduct, Check};
pub use delim::{each_row, num, split_quoted};
pub use join::{build, detect, InFile};
pub use lipid_standards::ERR_STANDARDS;
pub use model::{pol_of, table_json, Table};

/// An error of a reader: `key` is the stable name the page maps to a message («columns», «empty», «noTable»).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportError {
    pub key: &'static str,
    pub msg: String,
}

impl ImportError {
    pub fn new(key: &'static str, msg: &str) -> ImportError {
        ImportError {
            key,
            msg: msg.into(),
        }
    }
}

pub use gnps::{read_gnps_library, read_gnps_network};
pub use mgf::{attach_ms2, read_mgf};
pub use msdial::{parse_spectrum, read_msdial};
pub use mzmine::{merge_annotations, read_edges, read_full, read_quant, strip_mzml};
pub use mztab::read_mztab;

/// A comparison treats omitted areas as zero. Validate detected cells before
/// the sparse importer discards the distinction between invalid and absent.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_for_compare(text: &str, name: &str) -> Result<Table, ImportError> {
    mzmine::read_rows(text, name, 0, 0, true)
}

fn area_columns(samples: &[(String, usize)], states: &[(String, usize)]) -> Vec<(usize, usize)> {
    samples
        .iter()
        .filter_map(|(sample, area)| {
            states
                .iter()
                .find(|(s, _)| s == sample)
                .map(|(_, state)| (*area, *state))
        })
        .collect()
}

fn validate_areas(pairs: &[(usize, usize)], r: &[String], row: usize) -> Result<(), ImportError> {
    use delim::{cell, num, txt};
    for &(area, state) in pairs {
        if txt(cell(r, Some(state))).eq_ignore_ascii_case("detected")
            && num(cell(r, Some(area))).is_none()
        {
            return Err(ImportError::new(
                "area",
                &format!("invalid detected area at row {row}, column {}", area + 1),
            ));
        }
    }
    Ok(())
}
