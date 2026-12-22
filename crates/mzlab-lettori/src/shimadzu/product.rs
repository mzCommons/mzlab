//! The product-ion scans that a triple quadrupole writes among its MRM events: records of `TLM Raw Data` of type 14 (an MRM record is type 15), profile data of Q3 at a fixed Q1.
//! Inside the zlib stream: the 44-byte head of every record (event at 8, type `u16` at 20, polarity at 36, sample count at 40), Q1 twice, the first and the last m/z of Q3 (all `u32`, m/z × 100)
//! and one `u32` intensity per sample, evenly spaced over that range. The other scan types have not been seen in a file: they stay counted as not decoded.

use super::rec::COUNTS;

/// The type of a product-ion record.
const PRODUCT: u16 = 14;
/// Bytes before the intensities.
const HEAD: usize = 60;
/// The m/z of the head are integers of this fraction.
const SCALE: f64 = 100.0;

/// What the head of a product-ion record says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Product {
    /// Event of the method, from 1.
    pub event: u32,
    pub polarity: i8,
    /// Q1 × 100.
    q1: u32,
    /// Range of Q3 × 100.
    low: u32,
    high: u32,
    n: usize,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl Product {
    /// The head of a decompressed record; `None` when it is not a product-ion scan or its length is not the one it declares.
    pub(super) fn of(r: &[u8]) -> Option<Product> {
        let kind = u16::from_le_bytes(r.get(20..22)?.try_into().ok()?);
        let n = usize::try_from(u32_at(r, 40)?).ok()?;
        let (q1, q1_end) = (u32_at(r, 44)?, u32_at(r, 48)?);
        let (low, high) = (u32_at(r, 52)?, u32_at(r, 56)?);
        let whole = n.checked_mul(4)?.checked_add(HEAD)? == r.len();
        (kind == PRODUCT && whole && n > 0 && q1 > 0 && q1 == q1_end && low < high).then_some(
            Product {
                event: u32_at(r, 8)?,
                polarity: match u32_at(r, 36)? {
                    0 => 1,
                    1 => -1,
                    _ => 0,
                },
                q1,
                low,
                high,
                n,
            },
        )
    }

    /// The m/z Q1 is parked at.
    pub(super) fn precursor(&self) -> f64 {
        f64::from(self.q1) / SCALE
    }

    /// The Q3 range the record declares. It is wider than the range of the method (a margin on each side, which the TIC of the file leaves out).
    pub(super) fn window(&self) -> (f64, f64) {
        (f64::from(self.low) / SCALE, f64::from(self.high) / SCALE)
    }

    pub(super) fn filter(&self) -> String {
        format!(
            "Q3 event {} product ion {}",
            self.event.max(1),
            self.precursor()
        )
    }

    /// The samples of the record `r` this head was read from: (m/z, counts).
    pub(super) fn points(&self, r: &[u8]) -> Vec<(f64, u64)> {
        let n = self.n as f64;
        let (low, range) = (f64::from(self.low), f64::from(self.high - self.low));
        r.get(HEAD..)
            .unwrap_or(&[])
            .chunks_exact(4)
            .take(self.n)
            .enumerate()
            .map(|(j, b)| {
                let y = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                // one division, so that a step of 0.1 gives the m/z nearest to its decimal value
                let mz = (low * n + j as f64 * range) / (n * SCALE);
                (mz, u64::from(y & COUNTS))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: u16, q1: (u32, u32), range: (u32, u32), y: &[u32]) -> Vec<u8> {
        let mut r = vec![0u8; 44];
        r[8] = 3;
        r[20..22].copy_from_slice(&kind.to_le_bytes());
        r[36] = 1;
        r[40..44].copy_from_slice(&(y.len() as u32).to_le_bytes());
        for v in [q1.0, q1.1, range.0, range.1].iter().chain(y) {
            r.extend_from_slice(&v.to_le_bytes());
        }
        r
    }

    #[test]
    fn a_product_ion_record_gives_its_axis_and_its_counts() {
        let r = record(14, (30050, 30050), (4900, 4950), &[0, 5, 9 | !COUNTS, 0, 2]);
        let p = Product::of(&r).expect("product-ion record");
        assert_eq!((p.event, p.polarity, p.precursor()), (3, -1, 300.5));
        assert_eq!(p.window(), (49.0, 49.5));
        let want = vec![(49.0, 0), (49.1, 5), (49.2, 9), (49.3, 0), (49.4, 2)];
        assert_eq!(p.points(&r), want);
    }

    #[test]
    fn a_record_that_is_not_one_is_left_alone() {
        let good = record(14, (30050, 30050), (4900, 4950), &[1, 2]);
        assert!(Product::of(&good[..good.len() - 1]).is_none());
        assert!(Product::of(&good[..30]).is_none());
        for r in [
            record(15, (30050, 30050), (4900, 4950), &[1, 2]),
            record(14, (30050, 40050), (4900, 4950), &[1, 2]),
            record(14, (30050, 30050), (4950, 4950), &[1, 2]),
            record(14, (30050, 30050), (4900, 4950), &[]),
        ] {
            assert!(Product::of(&r).is_none());
        }
    }
}
