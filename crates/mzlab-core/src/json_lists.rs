//! What `Out` writes besides numbers and text: a list of texts, a list of positions, an optional text.

use super::Out;

impl Out {
    /// `["a","b"]`.
    pub fn strs(&mut self, v: &[impl AsRef<str>]) -> &mut Self {
        self.raw("[");
        for (i, s) in v.iter().enumerate() {
            self.raw(if i > 0 { "," } else { "" }).str(s.as_ref());
        }
        self.raw("]")
    }

    /// `[0,3]`: positions of atoms, rows or files.
    pub fn indices(&mut self, v: &[usize]) -> &mut Self {
        self.raw("[");
        for (i, x) in v.iter().enumerate() {
            self.raw(if i > 0 { "," } else { "" }).int(*x as i64);
        }
        self.raw("]")
    }

    /// The text, or `null`.
    pub fn opt_str(&mut self, v: Option<&str>) -> &mut Self {
        match v {
            Some(s) => self.str(s),
            None => self.raw("null"),
        }
    }
}
