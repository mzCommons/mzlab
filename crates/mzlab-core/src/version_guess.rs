//! A format version no real file verified, read with the nearest known layout: one entry of `method/1.warnings` for every maker, with the numbers apart
//! from the sentence. `format` and `mark` are the names of `known-formats.json`, so the page and the CLI can say what is new.

use crate::method::{obj, V};

/// The key of the entry.
pub const KEY: &str = "meta.versionGuessed";

/// The version `found` of the `mark` of a `format`, read with the layout of `read_as`; `place` is the sentence for the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guess {
    pub format: &'static str,
    pub mark: &'static str,
    pub found: String,
    pub read_as: String,
    pub place: String,
}

impl Guess {
    /// `{key, place, version: {format, mark, found, read_as}}`.
    pub fn note(&self) -> Option<V> {
        let version = obj(vec![
            ("format", Some(V::s(self.format))),
            ("mark", Some(V::s(self.mark))),
            ("found", Some(V::s(&*self.found))),
            ("read_as", Some(V::s(&*self.read_as))),
        ]);
        obj(vec![
            ("key", Some(V::s(KEY))),
            ("place", Some(V::s(&*self.place))),
            ("version", version),
        ])
    }
}
