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
    let Some((_, ids)) = read_meta(r, size)? else {
        return Ok(None);
    };
    let Ok(k) = ids.binary_search(&id) else {
        return Ok(None);
    };
    let o = open(r, size, "table")?;
    let off = o.col(
        r,
        size,
        "interp_off",
        "u32",
        Some((k, k + 2)),
        u32::from_le_bytes,
    )?;
    let (a, b) = (off[0] as usize, off[1] as usize);
    let bytes = o.col(r, size, "interp", "u8", Some((a, b)), |x: [u8; 1]| x[0])?;
    String::from_utf8(bytes).map(Some).map_err(|_| bad())
}

/// `,"change":{..}` of every row with an id in `ids` that was interpreted: the first modification of its `interp/1` without the alternatives, or null and,
/// for a product no hypothesis explains, `,"why":{..}`. Empty for a file without the block.
pub fn changes<R: ReadAt>(r: &mut R, size: u64, ids: &[u32]) -> Result<Vec<(u32, String)>> {
    let Some((_, have)) = read_meta(r, size)? else {
        return Ok(Vec::new());
    };
    let o = open(r, size, "table")?;
    let off = o.col(r, size, "interp_off", "u32", None, u32::from_le_bytes)?;
    let mut out = Vec::new();
    for &id in ids {
        let Ok(k) = have.binary_search(&id) else {
            continue;
        };
        let (Some(&a), Some(&b)) = (off.get(k), off.get(k + 1)) else {
            return Err(bad());
        };
        let at = Some((a as usize, b as usize));
        let bytes = o.col(r, size, "interp", "u8", at, |x: [u8; 1]| x[0])?;
        out.push((id, change_of(&parse(&bytes)?)));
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
