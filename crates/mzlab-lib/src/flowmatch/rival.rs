//! The order and the cut of the candidates of one query, and the rival the cut would hide: the best hit of another compound. Without it the spectra of one
//! compound that fill `top_n` look like a match with no competitor, and `annot.level` calls it distinct.

use super::{Cand, Libs};
use crate::compound::{id_of, same};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out};
use mzlab_picchi::sortc::SortC;

/// The best hit of another compound, by name, key and score.
pub(crate) struct Rival {
    name: String,
    inchikey: String,
    score: f64,
}

/// Sorts by score and keeps `top`; the first hit of the precursor window carries its rival when no kept one is of another compound.
pub(super) fn cut(libs: &Libs, c: &mut Vec<Cand>, top: usize) -> Result<()> {
    c.sortc_by(|a, b| b.score.total_cmp(&a.score).then(a.index.cmp(&b.index)));
    let rest = c.split_off(top.min(c.len()));
    // an analogue has a mass of its own: it competes with nothing
    let Some(best) = c.iter().position(|h| h.delta == 0.0) else {
        return Ok(());
    };
    let meta = |h: &Cand| {
        libs.lib(h.lib)
            .meta(h.index)
            .map_err(|_| Error::new("err.flow.match.library"))
    };
    let mine = id_of(&meta(&c[best])?);
    let mut found = None;
    for (n, h) in c.iter().chain(&rest).enumerate().skip(best + 1) {
        let m = meta(h)?;
        if h.delta != 0.0 || same(&mine, &id_of(&m)) {
            continue;
        }
        found = (n >= c.len()).then_some(Rival {
            name: m.name,
            inchikey: m.inchikey,
            score: h.score,
        });
        break;
    }
    c[best].rival = found;
    Ok(())
}

/// `,"rival":{...}` of a hit that has one.
pub(super) fn write(o: &mut Out, r: &Option<Rival>) {
    if let Some(r) = r {
        o.raw(",\"rival\":{\"name\":").str(&r.name);
        o.raw(",\"inchikey\":").str(&r.inchikey);
        o.raw(",\"score\":").num(round(r.score, 6)).raw("}");
    }
}
