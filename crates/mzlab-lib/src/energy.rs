//! At how many collision energies a library spectrum was taken, from the text its source gives: a public package mixes spectra of one energy with
//! spectra merged or ramped over several, and its catalogue entry counts them (`energies`, written by the `build` example, shown before a download).

use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Energies {
    One,
    /// Merged, stepped or ramped: the text gives a list, a range or a ramp.
    Several,
    /// No energy, or a text that does not say which one of several it was.
    Unstated,
}

/// Reads the text of `Meta::ce` («20 eV», «20.0, 45.0, 60.0», «Ramp 5-60 V», «NCE_20_30_40»).
pub fn energies_of(ce: &str) -> Energies {
    let t = ce.to_ascii_lowercase();
    if ["ramp", "step", "ces"].iter().any(|w| t.contains(w)) {
        return Energies::Several;
    }
    // «15, 30 or 45» names the choices, not the energy; «scaled» depends on the precursor
    if t.contains(" or ") || t.contains("scaled") {
        return Energies::Unstated;
    }
    let mut last: Option<(f64, usize)> = None;
    let mut found = Energies::Unstated;
    for (from, to) in numbers(&t) {
        let Ok(v) = t[from..to].parse::<f64>() else {
            continue;
        };
        // numbers of one list have only separators between them: «65 eV FT-MS 2» is one energy
        if let Some((before, end)) = last {
            let list = t[end..from]
                .chars()
                .all(|c| matches!(c, ' ' | ',' | ';' | '-' | '/' | '_'));
            if list && v != before {
                return Energies::Several;
            }
        } else {
            found = Energies::One;
        }
        last = Some((v, to));
    }
    found
}

/// The byte ranges of the unsigned decimal numbers of `t`.
fn numbers(t: &str) -> Vec<(usize, usize)> {
    let (b, mut out, mut i) = (t.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let from = i;
        while i < b.len()
            && (b[i].is_ascii_digit()
                || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)))
        {
            i += 1;
        }
        out.push((from, i));
    }
    out
}

/// The spectra of a library by `Energies`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnergyCounts {
    pub one: u64,
    pub several: u64,
    pub unstated: u64,
}

impl EnergyCounts {
    pub fn add(&mut self, ce: &str) {
        *match energies_of(ce) {
            Energies::One => &mut self.one,
            Energies::Several => &mut self.several,
            Energies::Unstated => &mut self.unstated,
        } += 1;
    }

    pub fn to_value(self) -> Value {
        json!({"one": self.one, "several": self.several, "unstated": self.unstated})
    }

    /// The `energies` of a catalogue entry; `None` when it has none or one that is not three counts.
    pub fn from_value(v: Option<&Value>) -> Option<EnergyCounts> {
        let n = |k: &str| v?.get(k)?.as_u64();
        Some(EnergyCounts {
            one: n("one")?,
            several: n("several")?,
            unstated: n("unstated")?,
        })
    }
}

#[cfg(test)]
#[path = "energy_tests.rs"]
mod tests;
