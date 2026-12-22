//! What a row of `annot.level@1` says when it has no name: no spectrum, no library, no candidate, candidates the rule cannot rate or a search that failed, and the clue of a unit-resolution match.
//! The states are read from the inputs (the MGF ids, the `status` of a `candidates/1` file); they never change a level.

use super::{Assessment, Evidence};
use mzlab_core::json::{Out, Value};

/// Why a query has no library evidence, or the clue that stands in place of a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    NoSpectrum,
    NoLibrary,
    NoCandidate,
    /// Candidates were found, but none has the score the profile reads (a cosine-only hit) or reaches the threshold (a weak analogue).
    Unrated,
    SearchFailed,
    /// Unit resolution: the best hit is a nominal-mass clue, not an identification.
    Clue,
}

impl State {
    pub fn id(self) -> &'static str {
        match self {
            State::NoSpectrum => "no_spectrum",
            State::NoLibrary => "no_library",
            State::NoCandidate => "no_candidate",
            State::Unrated => "unrated",
            State::SearchFailed => "search_failed",
            State::Clue => "clue",
        }
    }
}

/// What the files say about the search: the status each `candidates/1` file declares (`failed`, `no_library`, else searched), and the query ids of the MGF when given.
pub struct Searched {
    failed: bool,
    no_library: bool,
    spectra: Option<Vec<String>>,
}

impl Searched {
    pub fn new(libs: &[Value], spectra: Option<Vec<String>>) -> Searched {
        let status = |s: &str| {
            libs.iter()
                .any(|d| d.get("status").and_then(Value::str) == Some(s))
        };
        Searched {
            failed: status("failed"),
            // one library that was searched is enough: the other files do not make it "no library"
            no_library: libs
                .iter()
                .all(|d| d.get("status").and_then(Value::str) == Some("no_library")),
            spectra,
        }
    }

    /// The state of a row with no name (`a.best` empty), in the order of the cause: candidates that were not rated, a missing spectrum, a failed search, no library.
    pub fn of_unnamed(&self, id: &str, e: &Evidence) -> State {
        if !e.cands.is_empty() || !e.analogs.is_empty() {
            State::Unrated
        } else if self
            .spectra
            .as_ref()
            .is_some_and(|s| !s.iter().any(|q| q == id))
        {
            State::NoSpectrum
        } else if self.failed {
            State::SearchFailed
        } else if self.no_library {
            State::NoLibrary
        } else {
            State::NoCandidate
        }
    }
}

/// At unit resolution a match that would reach the cap is a clue and gives no level: the row keeps level 0 and names the hit.
pub fn unit_clue(a: &mut Assessment) -> Option<State> {
    if a.why == "tetto" {
        a.level = "0".into();
        a.why = "clue";
        return Some(State::Clue);
    }
    None
}

/// The `state` member of a row.
pub fn write(out: &mut Out, s: State) {
    out.raw(",\"state\":").str(s.id());
}
