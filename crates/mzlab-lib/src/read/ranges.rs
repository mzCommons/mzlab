//! The records of a precursor range: the table is sorted by polarity, then precursor.

use super::*;

impl<S: Source> Library<S> {
    /// First index whose key (polarity key, precursor) is not less than the given one.
    fn lower_bound(&self, pk: u8, prec: f64) -> Result<u32> {
        let less = |e_pk: u8, e_prec: f64| e_pk < pk || (e_pk == pk && e_prec < prec);
        let dir = &self.table.entries;
        // last chunk whose first key is less than the target
        let c = dir.partition_point(|e| less(e.first_pol_key, e.first_prec));
        if c == 0 {
            return Ok(0);
        }
        let ci = to_u32(c - 1)?;
        let chunk = self.chunk(Kind::Table, ci)?;
        let n_in = chunk.len() / self.rec_len;
        let (mut lo, mut hi) = (0usize, n_in);
        while lo < hi {
            let m = (lo + hi) / 2;
            let r = SpecRec::from_bytes(tail(&chunk, m * self.rec_len, "chunk")?);
            if less(pol_key(r.pol), r.prec) {
                lo = m + 1;
            } else {
                hi = m;
            }
        }
        Ok(ci * RECORDS_PER_TABLE_CHUNK + to_u32(lo)?)
    }

    /// Spectra of polarity key `pk` (0 negative, 1 unknown, 2 positive) with a precursor in `[lo, hi]`: a contiguous index range.
    pub fn range_for_pol(&self, pk: u8, lo: f64, hi: f64) -> Result<std::ops::Range<u32>> {
        let a = self.lower_bound(pk, lo)?;
        let b = if hi.is_infinite() {
            self.lower_bound(pk + 1, f64::NEG_INFINITY)?
        } else {
            self.upper_bound(pk, hi)?
        };
        Ok(a..b.max(a))
    }

    fn upper_bound(&self, pk: u8, prec: f64) -> Result<u32> {
        // first key greater than (pk, prec): lower bound of the next representable precursor
        self.lower_bound(
            pk,
            f64::from_bits(if prec >= 0.0 {
                prec.to_bits() + 1
            } else {
                prec.to_bits() - 1
            }),
        )
    }

    /// Index ranges to look at for a query of polarity `pol` (+1, -1, 0 = any); spectra of unknown polarity are always kept.
    /// Entries without a precursor (electron ionisation, precursor 0) are never in these ranges: no window of any width reaches them; `ei_ranges` gives them.
    pub fn ranges(&self, pol: i8, lo: f64, hi: f64) -> Result<Vec<std::ops::Range<u32>>> {
        let lo = lo.max(f64::MIN_POSITIVE);
        let keys: &[u8] = match pol {
            p if p > 0 => &[1, 2],
            p if p < 0 => &[0, 1],
            _ => &[0, 1, 2],
        };
        let mut out = Vec::new();
        for &k in keys {
            let r = self.range_for_pol(k, lo, hi)?;
            if !r.is_empty() {
                out.push(r);
            }
        }
        Ok(out)
    }

    /// The entries with no precursor (electron ionisation) of polarity `pol` (+1, -1, 0 = any, unknown polarity always kept): precursor 0 sorts first in each polarity.
    pub fn ei_ranges(&self, pol: i8) -> Result<Vec<std::ops::Range<u32>>> {
        let keys: &[u8] = match pol {
            p if p > 0 => &[1, 2],
            p if p < 0 => &[0, 1],
            _ => &[0, 1, 2],
        };
        let mut out = Vec::new();
        for &k in keys {
            let r = self.range_for_pol(k, 0.0, 0.0)?;
            if !r.is_empty() {
                out.push(r);
            }
        }
        Ok(out)
    }

    // ------------------------------------------------ Flash indexes
}
