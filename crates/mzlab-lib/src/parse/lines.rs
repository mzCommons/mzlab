//! The text libraries, line by line: MSP and AMDIS `.msl`, MGF, MassBank records.

use super::*;

/// The lines of a MassBank record that hold one value.
const MASSBANK: [(&str, K); 12] = [
    ("ACCESSION", K::Accession),
    ("RECORD_TITLE", K::RecordTitle),
    ("CH$NAME", K::ChName),
    ("CH$FORMULA", K::Formula),
    ("CH$SMILES", K::Smiles),
    ("CH$IUPAC", K::Inchi),
    ("AC$INSTRUMENT", K::Instrument),
    ("AC$INSTRUMENT_TYPE", K::InstrumentType),
    ("LICENSE", K::License),
    ("AUTHORS", K::Authors),
    ("COPYRIGHT", K::Copyright),
    ("PUBLICATION", K::Publication),
];
/// The «SUBKEY value» lines of a MassBank record. `ION_TYPE` is the older name of `PRECURSOR_TYPE`, which is read first.
const MASSBANK_SUB: [(&str, &str, K); 13] = [
    ("CH$LINK", "INCHIKEY", K::InchiKey),
    ("AC$CHROMATOGRAPHY", "RETENTION_TIME", K::RetentionTime),
    ("AC$CHROMATOGRAPHY", "KOVATS_RTI", K::KovatsRi),
    ("AC$CHROMATOGRAPHY", "KOVATS_RI", K::KovatsRi),
    ("AC$CHROMATOGRAPHY", "RETENTION_INDEX", K::RetentionIndex),
    ("AC$CHROMATOGRAPHY", "COLUMN_NAME", K::ColumnName),
    ("AC$MASS_SPECTROMETRY", "ION_MODE", K::IonMode),
    ("AC$MASS_SPECTROMETRY", "IONIZATION", K::Ionization),
    (
        "AC$MASS_SPECTROMETRY",
        "COLLISION_ENERGY",
        K::CollisionEnergy,
    ),
    ("AC$MASS_SPECTROMETRY", "MS_TYPE", K::SpectrumType),
    ("MS$FOCUSED_ION", "PRECURSOR_M/Z", K::PrecursorMz),
    ("MS$FOCUSED_ION", "PRECURSOR_TYPE", K::PrecursorType),
    ("MS$FOCUSED_ION", "ION_TYPE", K::Adduct),
];

impl<F: FnMut(Spectrum)> Parser<F> {
    // ------------------------------------------------ MSP
    pub(super) fn msp(&mut self, l: &str) {
        let t = l.trim();
        if t.is_empty() {
            if self.cur.is_some() {
                self.emit();
            }
            return;
        }
        // A line starting with an ASCII digit cannot match `split_key` or `is_alphabetic`, so in a peak block it goes straight to `peaks_text`.
        if self.in_peaks
            && self.cur.is_some()
            && t.as_bytes().first().is_some_and(u8::is_ascii_digit)
        {
            let mode = self.comma_mode();
            if let Some(c) = self.cur.as_mut() {
                c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
            }
            return;
        }
        if let Some((k, v)) = split_key(t, ':') {
            let mut kb = [0u8; 32];
            let key = norm_key(k, &mut kb);
            // the peaks start with a number: a key after them («Comment: …») is a field too, never a peak
            if !self.in_peaks || key == "name" || !starts_number(t) {
                // a «Name:» line always starts a new record, even without the blank line
                if self.cur.is_some()
                    && key == "name"
                    && (self.in_peaks || self.cur.as_ref().is_some_and(|c| c.has(K::Name)))
                {
                    self.emit();
                }
                if self.cur.is_none() {
                    self.cur = Some(self.new_rec());
                }
                if key == "numpeaks" {
                    self.in_peaks = true;
                    if let Some(c) = self.cur.as_mut() {
                        c.stated = v.trim().parse().unwrap_or(0);
                        let cap = c.stated.min(MAX_RAW_PEAKS);
                        if cap > c.mz.capacity() {
                            c.mz.reserve(cap - c.mz.len());
                            c.it.reserve(cap - c.it.len());
                        }
                    }
                    return;
                }
                if let Some(c) = self.cur.as_mut() {
                    c.field_str(key, v.trim());
                }
                return;
            }
        }
        // a line of words is no peak, whatever numbers it holds
        if t.starts_with(char::is_alphabetic) {
            return;
        }
        if self.cur.is_none() {
            if !starts_number(t) {
                return;
            }
            self.cur = Some(self.new_rec());
        }
        self.in_peaks = true;
        let mode = self.comma_mode();
        if let Some(c) = self.cur.as_mut() {
            c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
        }
    }

    // ------------------------------------------------ MGF
    pub(super) fn mgf(&mut self, l: &str) {
        let t = l.trim();
        if t.is_empty() {
            return;
        }
        if starts_with_ci(t, "BEGIN IONS") {
            if self.cur.is_some() {
                self.drop_broken();
            }
            self.cur = Some(self.new_rec());
            self.in_peaks = false;
            return;
        }
        if starts_with_ci(t, "END IONS") {
            if self.cur.is_some() {
                self.emit();
            } else {
                // A closing marker without the opening one is a broken record, not a global setting.
                self.drop_broken();
            }
            return;
        }
        let mode = self.comma_mode();
        let Some(c) = self.cur.as_mut() else { return };
        if !starts_number(t)
            && let Some((k, v)) = split_key(t, '=')
        {
            let mut kb = [0u8; 32];
            let key = norm_key(k, &mut kb);
            if key == "pepmass" {
                // the first token only (the second is the intensity of the precursor)
                let vt = v.trim();
                let first = vt.split_whitespace().next().unwrap_or(vt);
                // «PEPMASS=0.0» states nothing: PRECURSOR_MZ may
                let (p, ambig) = parse_float_with(first, mode);
                if ambig {
                    self.ev.note_token(first);
                }
                if p.is_finite() && p != 0.0 {
                    c.field(K::PrecursorMz, first);
                }
            } else {
                c.field_str(key, v.trim());
            }
            return;
        }
        if t.starts_with(char::is_alphabetic) {
            return;
        }
        self.in_peaks = true;
        c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
    }

    // ------------------------------------------------ MassBank record
    pub(super) fn massbank(&mut self, l: &str) {
        let t = l.trim();
        if t == "//" {
            self.emit();
            return;
        }
        if t.is_empty() {
            return;
        }
        let is_key_line = !l.starts_with([' ', '\t']) && split_key_mb(t).is_some();
        if self.in_peaks && !is_key_line {
            let mode = self.comma_mode();
            if let Some(c) = self.cur.as_mut() {
                c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
            }
            return;
        }
        let Some((k, v)) = split_key_mb(t) else {
            return;
        };
        if k == "ACCESSION" && self.cur.as_ref().is_some_and(|c| c.has(K::Accession)) {
            self.emit();
        }
        self.in_peaks = false;
        if self.cur.is_none() {
            self.cur = Some(self.new_rec());
        }
        let Some(c) = self.cur.as_mut() else { return };
        let v = v.trim();
        if k == "PK$PEAK" {
            self.in_peaks = true;
        } else if k == "PK$NUM_PEAK" {
            c.stated = v.parse().unwrap_or(0);
        } else if let Some((_, key)) = MASSBANK.iter().find(|(line, _)| *line == k) {
            c.field(*key, v);
        } else if let Some((sub, x)) = v.split_once(char::is_whitespace) {
            let named =
                |(line, name, _): &&(&str, &str, K)| *line == k && sub.eq_ignore_ascii_case(name);
            if let Some((_, _, key)) = MASSBANK_SUB.iter().find(named) {
                c.field(*key, x.trim());
            }
        }
    }
}

/// Whether a line starts like a number: a peak, not a key.
pub(super) fn starts_number(t: &str) -> bool {
    t.starts_with(|c: char| c == '-' || c == '+' || c == '.' || c.is_ascii_digit())
}

/// `KEY<sep>value` where KEY starts with a letter and goes on with letters, digits, spaces, «_», «-» and the signs of «Precursor m/z» and «Collision energy (eV)».
pub(super) fn split_key(t: &str, sep: char) -> Option<(&str, &str)> {
    let i = t.find(sep)?;
    let k = &t[..i];
    let mut ch = k.chars();
    let first = ch.next()?;
    let ok = (first.is_ascii_alphabetic() || (sep == '=' && first == '_'))
        && k.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || c == ' '
                || c == '_'
                || matches!(c, '-' | '/' | '(' | ')' | '.')
                || (sep == ':' && c == '#')
        });
    ok.then(|| (k.trim_end(), &t[i + sep.len_utf8()..]))
}

/// MassBank keys («CH$NAME», «AC$MASS_SPECTROMETRY», «LICENSE») end at the first colon.
pub(super) fn split_key_mb(t: &str) -> Option<(&str, &str)> {
    let i = t.find(':')?;
    let k = &t[..i];
    (!k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '$' || c == '_'))
    .then(|| (k, &t[i + 1..]))
}
