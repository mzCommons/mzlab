//! The reading half of the block `interp` of a `.mzfeat` (`interp/1`, written by `interp::store`): the meta key and the text of one row. Outside the feature
//! `interp` so that a step that only reads the block (`tp.pillars`, `.wasm` `flowtab`) does not carry the interpretation engine.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, write_value, Out, Value};

use crate::store::bad;
use crate::store_read::{open, Opened};

/// The block of a `.mzfeat` open for many rows: the meta of the file, which grows with the rows, is parsed and checked once and not at every row.
pub struct Rows {
    open: Opened,
    /// The ids of the interpreted rows, ascending.
    pub ids: Vec<u32>,
}

impl Rows {
    /// `None` for a file without the block.
    pub fn open<R: ReadAt>(r: &mut R, size: u64) -> Result<Option<Rows>> {
        let open = open(r, size, "table")?;
        if open.meta.get("interp").is_none() {
            return Ok(None);
        }
        let ids = open.col(r, size, "interp_id", "u32", None, u32::from_le_bytes)?;
        Ok(Some(Rows { open, ids }))
    }

    /// The meta key `interp`.
    pub fn meta(&self) -> &Value {
        self.open.meta.get("interp").unwrap_or(&Value::Null)
    }

    /// The JSON of the row with id `id`, `None` when the row was not interpreted. `r` and `size` are those given to `open`.
    pub fn text<R: ReadAt>(&self, r: &mut R, size: u64, id: u32) -> Result<Option<String>> {
        let Ok(k) = self.ids.binary_search(&id) else {
            return Ok(None);
        };
        let (o, at) = (&self.open, Some((k, k + 2)));
        let off = o.col(r, size, "interp_off", "u32", at, u32::from_le_bytes)?;
        let (a, b) = (off[0] as usize, off[1] as usize);
        let bytes = o.col(r, size, "interp", "u8", Some((a, b)), |x: [u8; 1]| x[0])?;
        String::from_utf8(bytes).map(Some).map_err(|_| bad())
    }
}

/// The meta key `interp` of a `.mzfeat` and the ids of the interpreted rows; `None` for a file without the block.
pub fn read_meta<R: ReadAt>(r: &mut R, size: u64) -> Result<Option<(Value, Vec<u32>)>> {
    Ok(Rows::open(r, size)?.map(|rows| (rows.meta().clone(), rows.ids)))
}

/// The JSON of the row with id `id`, `None` when the row was not interpreted or the file has no block. It opens the file: for several rows use `Rows`.
pub fn read_row<R: ReadAt>(r: &mut R, size: u64, id: u32) -> Result<Option<String>> {
    match Rows::open(r, size)? {
        Some(rows) => rows.text(r, size, id),
        None => Ok(None),
    }
}

/// `,"change":{..}` of every row with an id in `ids` that was interpreted: the first modification of its `interp/1` without the alternatives, or null and,
/// for a product no hypothesis explains, `,"why":{..}`. Empty for a file without the block.
pub fn changes<R: ReadAt>(r: &mut R, size: u64, ids: &[u32]) -> Result<Vec<(u32, String)>> {
    let mut out = Vec::new();
    let Some(rows) = Rows::open(r, size)? else {
        return Ok(out);
    };
    for &id in ids {
        if let Some(text) = rows.text(r, size, id)? {
            out.push((id, change_of(&parse(text.as_bytes())?)));
        }
    }
    Ok(out)
}

fn change_of(row: &Value) -> String {
    let mut o = Out::default();
    o.raw(",\"change\":");
    match row.get("change") {
        Some(Value::Obj(m)) => {
            o.raw("{");
            for (i, (k, v)) in m.iter().filter(|(k, _)| k != "alternatives").enumerate() {
                o.raw(if i > 0 { "," } else { "" }).str(k).raw(":");
                write_value(&mut o, v);
            }
            o.raw("}");
        }
        _ => {
            o.raw("null");
            if let Some(why) = row.get("why") {
                o.raw(",\"why\":");
                write_value(&mut o, why);
            }
        }
    }
    o.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The structure of a product and its predicted logP reach the products table as they are in the row; a product without a structure has neither.
    #[test]
    fn the_structure_and_its_logp_go_to_the_table_with_the_change() {
        let row = |text: &str| change_of(&parse(text.as_bytes()).unwrap());
        assert_eq!(
            row(
                r#"{"change":{"delta":"+O","smiles":"c1ccccc1O","logp_pred":1.39,"alternatives":[]}}"#
            ),
            r#","change":{"delta":"+O","smiles":"c1ccccc1O","logp_pred":1.39}"#
        );
        assert_eq!(
            row(r#"{"change":{"delta":"+O","source":"rule"}}"#),
            r#","change":{"delta":"+O","source":"rule"}"#
        );
    }
}
