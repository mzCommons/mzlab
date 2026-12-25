//! The light table of a `Library`: scale and precursor of every spectrum, for the search.

use super::*;

/// Most bytes of the spectra table read at once when the light table is built.
const LIGHT_READ: u64 = 4 << 20;

impl<S: Source> Library<S> {
    /// The light table (built on first call, outside the block cache).
    pub fn light(&self) -> Result<&Light> {
        if let Some(l) = self.light.get() {
            return Ok(l);
        }
        let n = self.header.n_spectra as usize;
        let mut recs = vec_with_capacity::<LightRec>(n)?;
        let mut push_recs = |raw: &[u8]| {
            for r in raw.chunks_exact(self.rec_len) {
                let rec = SpecRec::from_bytes(r);
                recs.push(LightRec {
                    ln_scale: if rec.scale > 0.0 {
                        libm::log(rec.scale as f64)
                    } else {
                        0.0
                    },
                    scale: rec.scale,
                    precq: crate::clean::quant_mz(rec.prec),
                });
            }
        };
        let entries = &self.table.entries;
        let mut ci = 0;
        while let Some(first) = entries.get(ci) {
            if let Some(raw) = self.cache.borrow_mut().get((Kind::Table, to_u32(ci)?)) {
                push_recs(&raw);
                ci += 1;
                continue;
            }
            // The table chunks are stored raw and one after the other: one read serves a run of them (up to `LIGHT_READ` bytes).
            let mut end = ci + 1;
            let mut len = first.stored as u64;
            let mut next_at = first.offset + len;
            while let Some(e) = entries.get(end) {
                if e.offset != next_at
                    || len + e.stored as u64 > LIGHT_READ
                    || self.cache.borrow().contains((Kind::Table, to_u32(end)?))
                {
                    break;
                }
                len += e.stored as u64;
                next_at += e.stored as u64;
                end += 1;
            }
            let buf = read_vec(&self.src, self.table.off + first.offset, len)?;
            let mut at = 0usize;
            for e in entries.get(ci..end).unwrap_or_default() {
                let stored = buf
                    .get(at..at + e.stored as usize)
                    .ok_or_else(|| Error::corrupt("table"))?;
                if crc32c(stored) != e.crc || e.stored != e.raw {
                    return Err(Error::corrupt("crc"));
                }
                push_recs(stored);
                at += e.stored as usize;
            }
            ci = end;
        }
        if recs.len() != n {
            return Err(Error::corrupt("table"));
        }
        let _ = self.light.set(Light { recs });
        Ok(self.light.get().expect("just set"))
    }
}
