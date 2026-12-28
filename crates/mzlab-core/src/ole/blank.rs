//! The end of a copy of the right length that was not written to its end: an interrupted download or copy leaves zeros there.

use crate::idxread::ReadAt;

/// The largest sector of the container: a whole file ends with a sector in use, so it never ends with so many zeros.
pub(super) const STEP: u64 = 4096;

/// Where the zeros at the end of a file of `len` bytes start; `len` when they are fewer than a sector (a whole file) or the end does not read.
pub fn written(src: &mut dyn ReadAt, len: u64) -> u64 {
    let (mut end, mut step) = (len, STEP);
    while end > 0 {
        let n = step.min(end);
        // never over 1 MiB
        let mut b = vec![0; usize::try_from(n).unwrap_or_default()];
        if src.read_at(end - n, &mut b).is_err() {
            return len;
        }
        if let Some(last) = b.iter().rposition(|&v| v != 0) {
            end = end - n + last as u64 + 1;
            break;
        }
        end -= n;
        step = (2 * step).min(1 << 20);
    }
    if len - end < STEP {
        len
    } else {
        end
    }
}
