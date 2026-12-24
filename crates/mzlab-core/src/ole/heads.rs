//! What the reader of the oldest `.wiff` files asks of the container: the long headers of their streams, cut to the usual length, and a stream of its own.
use super::Ole;

/// The two lengths of the header of a stream in a `.wiff` (`Ole::long_heads`).
const SHORT_HEAD: usize = 32;
const LONG_HEAD: usize = 256;

impl Ole {
    /// Adds a stream the file does not have: `has` and `read` give it, `paths_list` does not.
    pub fn add_stream(&mut self, path: String, data: Vec<u8>) {
        self.added = Some((path, data));
    }

    /// True for a `.wiff` of the first Analyst QS programs: every stream of its samples and methods starts with 256 bytes of header instead of 32.
    /// `read` gives those streams with the header cut to 32 bytes, so that every offset is the known one.
    pub fn long_heads(&self) -> bool {
        self.long_heads
    }

    /// The table of samples says how long the headers are: its version (u32 at 4) is 0 or 1 in a file with long ones, and nothing but zeros fills them.
    pub(super) fn find_long_heads(&mut self) {
        self.long_heads = self
            .read_stream("SampleSubtree/SampleTable")
            .is_some_and(|b| {
                b.get(LONG_HEAD..).is_some_and(|rest| !rest.is_empty())
                    && b.get(4).is_some_and(|v| *v < 2)
                    && b.get(SHORT_HEAD..LONG_HEAD)
                        .is_some_and(|z| z.iter().all(|x| *x == 0))
            });
    }

    /// Cuts the header of the stream `path` to 32 bytes in a file with long ones.
    pub(super) fn trim_head(&self, path: &str, b: &mut Vec<u8>) {
        if self.long_heads
            && (path.starts_with("SampleSubtree/") || path.starts_with("MethodSubtree/"))
            && b.len() >= LONG_HEAD
        {
            b.drain(SHORT_HEAD..LONG_HEAD);
        }
    }
}
