//! The reading half of the block `interp` of a `.mzfeat` (`interp/1`, written by `interp::store`): the meta key and the text of one row. Outside the feature
//! `interp` so that a step that only reads the block (`tp.pillars`, `.wasm` `flowkinclass`) does not carry the interpretation engine.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, write_value, Out, Value};

use crate::store::bad;
use crate::store_read::open;

/// The meta key `interp` of a `.mzfeat` and the ids of the interpreted rows; `None` for a file without the block.
pub fn read_meta<R: ReadAt>(r: &mut R, size: u64) -> Result<Option<(Value, Vec<u32>)>> {
    let o = open(r, size, "table")?;
    let Some(m) = o.meta.get("interp").cloned() else {
        return Ok(None);
    };
    let ids = o.col(r, size, "interp_id", "u32", None, u32::from_le_bytes)?;
    Ok(Some((m, ids)))
}

/// The JSON of the row with id `id`, `None` when the row was not interpreted or the file has no block.
pub fn read_row<R: ReadAt>(r: &mut R, size: u64, id: u32) -> Result<Option<String>> {
    Ok(read_rows(r, size, &[id])?.pop().map(|x| x.1))
}

/// `read_row` of every id in `ids`, with its id; a row that was not interpreted is left out.
fn read_rows<R: ReadAt>(r: &mut R, size: u64, ids: &[u32]) -> Result<Vec<(u32, String)>> {
    let mut out = Vec::new();
    let Some((_, have)) = read_meta(r, size)? else {
        return Ok(out);
    };
    let o = open(r, size, "table")?;
    for &id in ids {
        let Ok(k) = have.binary_search(&id) else {
            continue;
        };
        let at = Some((k, k + 2));
        let off = o.col(r, size, "interp_off", "u32", at, u32::from_le_bytes)?;
        let (a, b) = (off[0] as usize, off[1] as usize);
        let bytes = o.col(r, size, "interp", "u8", Some((a, b)), |x: [u8; 1]| x[0])?;
        out.push((id, String::from_utf8(bytes).map_err(|_| bad())?));
    }
    Ok(out)
}

/// `,"change":{..}` of every row with an id in `ids` that was interpreted: the first modification of its `interp/1` without the alternatives, or null and,
/// for a product no hypothesis explains, `,"why":{..}`. Empty for a file without the block.
pub fn changes<R: ReadAt>(r: &mut R, size: u64, ids: &[u32]) -> Result<Vec<(u32, String)>> {
    read_rows(r, size, ids)?
        .into_iter()
        .map(|(id, text)| Ok((id, change_of(&parse(text.as_bytes())?))))
        .collect()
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
