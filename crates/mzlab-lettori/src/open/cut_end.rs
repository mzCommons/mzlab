//! A text file cut after its last scan: every scan is there, the closing tag of its root is not. The reader reads it and says it.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;

/// The bytes of the start of the file where the root opens, and those of the end where it closes (comments may follow it).
const START: u64 = 4096;
const END: u64 = 1 << 16;

/// Whether the file opens the element `root` and ends without closing it.
pub(super) fn unclosed(data: &mut dyn ReadAt, dim: u64, root: &str) -> Result<bool> {
    // `tag` with a `>` after it
    let mut holds = |from: u64, n: u64, tag: String| -> Result<bool> {
        // at most `END`
        let mut b = vec![0u8; n as usize];
        data.read_at(from, &mut b)?;
        let at = b.windows(tag.len()).position(|w| w == tag.as_bytes());
        Ok(at.is_some_and(|i| b[i..].contains(&b'>')))
    };
    Ok(holds(0, dim.min(START), format!("<{root}"))?
        && !holds(dim.saturating_sub(END), dim.min(END), format!("</{root}"))?)
}

/// `unclosed` of an mzML, inside its index or not.
pub(super) fn cut_mzml(data: &mut dyn ReadAt, dim: u64) -> Result<bool> {
    Ok(unclosed(data, dim, "indexedmzML")? || unclosed(data, dim, "mzML")?)
}

#[cfg(test)]
mod tests {
    use super::unclosed;

    fn cut(text: &str) -> bool {
        let mut b = text.as_bytes().to_vec();
        let n = b.len() as u64;
        unclosed(&mut b, n, "mzData").unwrap()
    }

    #[test]
    fn only_a_root_that_opens_and_never_closes_is_cut() {
        assert!(!cut("<mzData version=\"1.05\"></mzData>\n"));
        assert!(!cut(&format!("<mzData>{}</mzData >", " ".repeat(9000))));
        assert!(!cut(
            "<mzData></mzData>\n<!-- a note > after the root -->\n"
        ));
        assert!(cut("<mzData version=\"1.05\"><spectrumList/></mzDat"));
        assert!(cut("<mzData version=\"1.05\"><spectrumList/></mzData"));
        assert!(cut(&format!("<mzData>{}", " ".repeat(9000))));
        assert!(!cut("<other>"));
        assert!(!cut(""));
    }
}
