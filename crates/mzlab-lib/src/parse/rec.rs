//! The record being parsed (known fields in a fixed array, peaks) and its conversion to a `Spectrum`; used by `Parser` only.

use super::*;

/// Declares the record fields that are read (normalised keys, see `key_of`): `K`, its number and `slot_of`. Any other key of a record is not kept.
macro_rules! keys {
    ($($name:ident = $lit:literal),* $(,)?) => {
        #[derive(Clone, Copy)]
        #[allow(clippy::enum_variant_names)]
        pub(super) enum K { $($name),* }
        pub(super) const N_KEYS: usize = [$($lit),*].len();
        pub(super) fn slot_of(k: &str) -> Option<K> {
            match k { $($lit => Some(K::$name),)* _ => None }
        }
    };
}

keys! {
    PrecursorMz = "precursormz", Precursor = "precursor", PrecursorSlash = "precursorm/z", PepMass = "pepmass",
    PrecursorType = "precursortype", Adduct = "adduct", IonAdduct = "ionadduct", Ion = "ion",
    IonMode = "ionmode", Polarity = "polarity", IonizationMode = "ionizationmode", Charge = "charge",
    Name = "name", Title = "title", CompoundName = "compoundname", ChName = "chname", RecordTitle = "recordtitle",
    CollisionEnergy = "collisionenergy", Ce = "ce", InstrumentType = "instrumenttype", Instrument = "instrument",
    Formula = "formula", MolFormula = "molformula", MolecularFormula = "molecularformula",
    InchiKey = "inchikey", InchiKeySmiles = "inchikeysmiles", InchiAux = "inchiaux", Inchi = "inchi", SourceInstrument = "sourceinstrument", Smiles = "smiles", IsomericSmiles = "isomericsmiles",
    Accession = "accession", SpectrumId = "spectrumid", LibId = "libid", Usi = "usi", Db = "db#", Id = "id",
    Authors = "authors", Author = "author", Pi = "pi", DataCollector = "datacollector", Copyright = "copyright", Publication = "publication", License = "license", Licence = "licence",
    RtInSeconds = "rtinseconds", RetentionTime = "retentiontime", Rt = "rt", RtInMinutes = "rtinminutes",
    RetentionTimeMin = "retentiontimemin",
    Ri = "ri", RetentionIndex = "retentionindex", Kovats = "kovats", KovatsRi = "kovatsri",
    KovatsRetentionIndex = "kovatsretentionindex", ColumnName = "columnname",
    Ionization = "ionization", IonizationType = "ionizationtype", Ionisation = "ionisation", SpectrumType = "spectrumtype", MsLevel = "mslevel",
    Form = "form", Mw = "mw", Cas = "cas#", CasNo = "casno", NistNo = "nist#", Comments = "comments",
}

const _: () = assert!(N_KEYS <= 128);

/// `key_of` into a stack buffer: no known key is longer than the buffer, so a longer one gives `""`, which is none of them.
pub(super) fn norm_key<'a>(k: &str, buf: &'a mut [u8; 32]) -> &'a str {
    let mut n = 0;
    for c in k
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .flat_map(|c| c.to_lowercase())
    {
        let w = c.len_utf8();
        let Some(out) = buf.get_mut(n..n + w) else {
            return "";
        };
        c.encode_utf8(out);
        n += w;
    }
    buf.get(..n)
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or("")
}

impl Default for Rec {
    fn default() -> Rec {
        Rec {
            vals: std::array::from_fn(|_| String::new()),
            set: 0,
            mz: Vec::new(),
            it: Vec::new(),
            extra_peaks: false,
            stated: 0,
            pairs: 0,
            beside: Vec::new(),
        }
    }
}

pub(super) struct Rec {
    /// The fields kept, by `K`; `set` tells which of them the record has (the first occurrence of a key wins).
    pub(super) vals: [String; N_KEYS],
    pub(super) set: u128,
    pub(super) mz: Vec<f64>,
    pub(super) it: Vec<f64>,
    pub(super) extra_peaks: bool,
    /// `Num Peaks` of the record, and the pairs read as the first two numbers of a line.
    pub(super) stated: usize,
    pairs: usize,
    /// The other pairs of the lines made of numbers only, `41 120  42 30`: peaks when the stated count says so (`take_beside`), else further columns.
    beside: Vec<(f64, f64)>,
}

impl Rec {
    /// Empties the record for the next one (the field strings keep their room).
    pub(super) fn reset(&mut self) {
        self.set = 0;
        self.mz.clear();
        self.it.clear();
        self.extra_peaks = false;
        (self.stated, self.pairs) = (0, 0);
        self.beside.clear();
    }

    /// Adds the pairs written beside the first one of their line when they make up exactly the stated number of peaks.
    fn take_beside(&mut self) {
        if !self.beside.is_empty() && self.pairs + self.beside.len() == self.stated {
            for (m, i) in std::mem::take(&mut self.beside) {
                self.peak(m, i);
            }
        }
    }

    pub(super) fn field(&mut self, k: K, v: &str) {
        let bit = 1u128 << (k as u32);
        if self.set & bit == 0 {
            self.set |= bit;
            if let Some(slot) = self.vals.get_mut(k as usize) {
                slot.clear();
                slot.push_str(v);
            }
        }
    }

    /// `field` by a normalised key; a key that is not one of the fields is dropped.
    pub(super) fn field_str(&mut self, key: &str, v: &str) {
        if let Some(k) = slot_of(key) {
            self.field(k, v);
        }
    }

    pub(super) fn has(&self, k: K) -> bool {
        self.set & (1u128 << (k as u32)) != 0
    }

    pub(super) fn peak(&mut self, m: f64, i: f64) {
        if m.is_finite() && i.is_finite() && m > 0.0 && i > 0.0 {
            if self.mz.len() < MAX_RAW_PEAKS {
                self.mz.push(m);
                self.it.push(i);
            } else {
                self.extra_peaks = true;
            }
        }
    }

    /// Peak text: segments split by «;», the first two numbers of each (JS `LibParser.peak`).
    /// A line that starts with «(» is the AMDIS `.msl` layout, `(41 120) (42 30)`: there each pair is a segment.
    /// Text in quotes is an annotation: its numbers and «;» are not peaks. `70:12 71:5` holds one pair per word.
    pub(super) fn peaks_text(&mut self, line: &str) {
        let line = &unquoted(line);
        let sep = if line.trim_start().starts_with('(') {
            '('
        } else {
            ';'
        };
        for seg in line.split(sep) {
            if seg.contains(':')
                && seg
                    .split_whitespace()
                    .nth(1)
                    .is_some_and(|w| w.contains(':'))
            {
                let pairs = seg.split_whitespace().map_while(|w| {
                    let (m, i) = w.split_once(':')?;
                    m.parse().ok().zip(i.parse().ok())
                });
                pairs.for_each(|(m, i)| self.peak(m, i));
                continue;
            }
            self.further_pairs(seg);
            let b = seg.as_bytes();
            let mut pos = 0;
            // «100,5 10,2»: decimals with a comma, when the two values are told apart by a space
            let comma = seg.split_whitespace().count() == 2 && decimal_comma(b);
            if let (Some((_, m)), Some((_, i))) = (
                find_number_c(b, &mut pos, comma),
                find_number_c(b, &mut pos, comma),
            ) {
                self.pairs += 1;
                self.peak(m, i);
            }
        }
    }

    /// Keeps the pairs after the first one of a line of four or more numbers, in even count, for `take_beside`.
    fn further_pairs(&mut self, seg: &str) {
        let n = seg.split_whitespace().count();
        if self.stated == 0 || n < 4 || n % 2 == 1 || self.beside.len() >= MAX_RAW_PEAKS {
            return;
        }
        let v: Option<Vec<f64>> = seg.split_whitespace().map(|w| w.parse().ok()).collect();
        for p in v.unwrap_or_default().chunks_exact(2).skip(1) {
            if let [m, i] = *p {
                self.beside.push((m, i));
            }
        }
    }

    pub(super) fn get(&self, keys: &[K]) -> Option<&str> {
        keys.iter()
            .find(|k| self.has(**k))
            .and_then(|k| self.vals.get(*k as usize))
            .map(|s| s.as_str())
    }
}

/// The line without what stands between quotes (an open quote ends the line).
fn unquoted(line: &str) -> std::borrow::Cow<'_, str> {
    if !line.contains('"') {
        return line.into();
    }
    line.split('"')
        .step_by(2)
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

/// The first positive precursor of the record: some sources write 0 in one field and the value in another.
fn precursor_of(c: &Rec) -> Option<f64> {
    [K::PrecursorMz, K::Precursor, K::PrecursorSlash, K::PepMass]
        .iter()
        .filter_map(|k| c.get(&[*k]))
        .map(parse_float)
        .find(|p| p.is_finite() && *p > 0.0)
}

/// The retention time of a record in minutes: minute keys as they are (a trailing «s»/«sec» unit means seconds), «rtinseconds» (MGF) divided by 60.
pub(super) fn rt_minutes(c: &Rec) -> Option<f64> {
    let secs = parse_float(c.get(&[K::RtInSeconds]).unwrap_or(""));
    if secs.is_finite() && secs >= 0.0 {
        return Some(secs / 60.0);
    }
    let raw = c.get(&[K::RetentionTime, K::Rt, K::RtInMinutes, K::RetentionTimeMin])?;
    let v = parse_float(raw);
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    let unit = raw
        .trim_start()
        .trim_start_matches(|ch: char| {
            ch.is_ascii_digit() || matches!(ch, '.' | ',' | '+' | '-' | 'e' | 'E')
        })
        .trim()
        .to_lowercase();
    // minutes, seconds or milliseconds; any other unit is not guessed (a time in an unknown unit would give a false difference)
    match unit.trim_end_matches('.') {
        "" | "m" | "min" | "mins" | "minute" | "minutes" => Some(v),
        "s" | "sec" | "secs" | "second" | "seconds" => Some(v / 60.0),
        "ms" | "msec" | "millisecond" | "milliseconds" => Some(v / 60_000.0),
        _ => None,
    }
}

/// The retention index of a record: `RI`, `RetentionIndex`, `Kovats`, MassBank `KOVATS_RTI` and `RETENTION_INDEX`; a plausible positive number only.
/// A value given per column type (`SemiStdNP=1200/3/15 StdNP=1190/…`, NIST exports) counts for the non-polar columns only, semi-standard first:
/// an index of a polar column is on another scale and would give a false difference. The same for a record that names a more polar column.
pub(super) fn ri_of(c: &Rec) -> Option<f64> {
    if c.get(&[K::ColumnName]).is_some_and(is_polar_column) {
        return None;
    }
    let raw = c.get(&[
        K::Ri,
        K::RetentionIndex,
        K::Kovats,
        K::KovatsRi,
        K::KovatsRetentionIndex,
    ])?;
    let of = |col: &str| {
        raw.split_whitespace().find_map(|t| {
            let (k, v) = t.split_once('=')?;
            k.eq_ignore_ascii_case(col).then_some(v)
        })
    };
    let v = parse_float(of("SemiStdNP").or_else(|| of("StdNP")).unwrap_or(raw));
    (v.is_finite() && v > 0.0 && v < 20_000.0).then_some(v)
}

/// A GC column more polar than the 5 % phenyl ones, by its name: a wax, or the phase number that comes first («DB-17MS», «Rtx-1701», «HP-88»).
/// A name that says neither counts as non-polar, like a record that names no column.
fn is_polar_column(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let number = name
        .split(|c: char| !c.is_ascii_digit())
        .find(|n| !n.is_empty());
    ["wax", "ffap", "peg"].iter().any(|w| name.contains(w))
        || matches!(
            number,
            Some(
                "17" | "23"
                    | "35"
                    | "50"
                    | "65"
                    | "88"
                    | "200"
                    | "210"
                    | "225"
                    | "502"
                    | "608"
                    | "624"
                    | "1301"
                    | "1701"
                    | "2330"
                    | "2340"
                    | "2380"
                    | "2560"
            )
        )
}

/// Electron ionisation named by the ionisation or the spectrum type («EI», «EI-B», «EI+», «GC-EI», «electron ionization»): the word EI by itself.
pub(super) fn is_ei(c: &Rec) -> bool {
    c.get(&[
        K::Ionization,
        K::IonizationType,
        K::Ionisation,
        K::SpectrumType,
    ])
    .is_some_and(|v| {
        let v = v.to_ascii_lowercase();
        v.contains("electron")
            || v.split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w == "ei")
    })
}

/// An EI record that does not name its ionisation, as the GC-MS programs export it (NIST MSP, AMDIS `.msl`): a catalogue field of those layouts (`MW`,
/// `CAS#`, `CASNO`, `NIST#`, `FORM`) and nothing that speaks of another ionisation or of MS/MS, so an MS/MS record that lost its precursor stays out.
/// The AMDIS export of mzLab says EI in `Comments` («RT=… min; EI; …»), others in the instrument type («GC-EI-TOF»): both count as a catalogue field.
fn is_plain_ei(c: &Rec) -> bool {
    let said = |keys: &[K]| {
        keys.iter()
            .any(|k| c.get(&[*k]).is_some_and(|v| !v.trim().is_empty()))
    };
    let instrument = c
        .get(&[K::InstrumentType, K::Instrument, K::SourceInstrument])
        .unwrap_or("")
        .to_ascii_uppercase();
    let mode = c.get(&[K::IonMode, K::Polarity, K::IonizationMode]);
    let comment = c.get(&[K::Comments]).unwrap_or("");
    let named = instrument.contains("GC-EI") || comment.split(';').any(|t| t.trim() == "EI");
    (named || said(&[K::Mw, K::Cas, K::CasNo, K::NistNo, K::Form]))
        && !said(&[
            K::PrecursorMz,
            K::Precursor,
            K::PrecursorSlash,
            K::PepMass,
            K::PrecursorType,
            K::Adduct,
            K::IonAdduct,
            K::Charge,
            K::CollisionEnergy,
            K::Ce,
            K::Ionization,
            K::IonizationType,
            K::Ionisation,
        ])
        && full_scan(c).unwrap_or(!said(&[K::SpectrumType]))
        && !["LC", "ESI", "APCI", "APPI", "MALDI"]
            .iter()
            .any(|w| instrument.contains(w))
        && mode.is_none_or(|m| !m.trim_start().starts_with(['n', 'N']))
        && adduct_in_name(c.get(&[K::Name]).unwrap_or("")).is_empty()
}

/// Whether the record says it is a full scan (`Spectrum_type: MS1`, `MSLEVEL: 1`) or the fragments of a chosen ion (`MS2`, `MSLEVEL: 2`); `None` when it
/// states no MS level (`Spectrum_type: Centroid`).
fn full_scan(c: &Rec) -> Option<bool> {
    let text = |k| c.get(&[k]).unwrap_or("").trim().to_ascii_lowercase();
    let kind = text(K::SpectrumType);
    if kind.contains("ms") {
        return Some(kind == "ms" || kind == "ms1");
    }
    let level = text(K::MsLevel);
    let level = level.strip_prefix("ms").unwrap_or(&level);
    (!is_placeholder(level)).then_some(level == "1")
}

/// The record states its molecular ion as the precursor (`[M]+`, `[M]+.`, `M+`): with no MS level it is a full EI scan.
fn is_molecular_ion(c: &Rec) -> bool {
    c.get(&[K::PrecursorType, K::Adduct, K::IonAdduct])
        .is_some_and(|a| {
            let core: String = a.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            core == "M" && a.contains('+')
        })
}

/// The «I know nothing» values sources write in a field (the same list as `clean_value` in `tools/librerie_extra.py`).
fn is_placeholder(v: &str) -> bool {
    let v = v.trim();
    ["", "N/A", "NA", "NULL", "NONE", "UNKNOWN", "0"]
        .iter()
        .any(|p| v.eq_ignore_ascii_case(p))
}

/// `AAAAAAAAAAAAAA-BBBBBBBBBB-N`, or its first block alone: `INCHIAUX` can also hold other text.
fn looks_like_key(v: &str) -> bool {
    let first = v.trim().split('-').next().unwrap_or("");
    first.len() == 14 && first.bytes().all(|c| c.is_ascii_uppercase())
}

/// The collision energy as text: mzmine writes a list even for one value (`[30.0]`, `[20.0, 40.0]`), so its brackets go.
fn energy_of(c: &Rec) -> String {
    let v = c.get(&[K::CollisionEnergy, K::Ce]).unwrap_or("").trim();
    limit(
        v.strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(v),
    )
}

/// The InChIKey of a record; when it gives only an InChI, the first block derived from it (14 letters, never a made-up second block).
fn inchikey_of(c: &Rec) -> String {
    // GNPS and mzmine write the InChIKey of an MGF record in `INCHIAUX`
    let aux = c.get(&[K::InchiAux]).filter(|k| looks_like_key(k));
    for key in [c.get(&[K::InchiKey, K::InchiKeySmiles]), aux] {
        let key = limit(key.unwrap_or(""));
        if !is_placeholder(&key) && !crate::inchikey::is_empty_key(&key) {
            return key;
        }
    }
    c.get(&[K::Inchi])
        .and_then(crate::inchikey::skeleton_from_inchi)
        .unwrap_or_default()
}

/// Who made the record and the notices its licence asks to keep: the authors, or the group leader and the operator that GNPS and mzmine state in their
/// place, then the copyright notice and the publication of a MassBank record.
fn credits_of(c: &Rec) -> String {
    let said = |k: K| c.get(&[k]).map(str::trim).filter(|v| !is_placeholder(v));
    let mut out = String::from(c.get(&[K::Authors, K::Author]).unwrap_or(""));
    if is_placeholder(&out) {
        // a number is not a person: elsewhere `pI` is an isoelectric point
        let named = |k: K| said(k).filter(|v| v.contains(char::is_alphabetic));
        let (lead, by) = (named(K::Pi), named(K::DataCollector));
        let by = by.filter(|b| lead.is_none_or(|l| !l.eq_ignore_ascii_case(b)));
        let who: Vec<&str> = lead.into_iter().chain(by).collect();
        if !who.is_empty() {
            out = who.join("; ");
        }
    }
    let mut note = |label: &str, text: &str| {
        let gap = if out.is_empty() { "" } else { " " };
        out.push_str(&format!("{gap}[{label}{text}]"));
    };
    if let Some(v) = said(K::Copyright) {
        let named = v.contains('©') || v.to_ascii_lowercase().contains("copyright");
        note(if named { "" } else { "Copyright: " }, v);
    }
    if let Some(v) = said(K::Publication) {
        note(PUBLICATION_NOTE, v);
    }
    limit(&out)
}

/// The identifier of the record at its source. MSnLib and mzmine number the spectra of each file from 1: such a number says nothing without the file,
/// so the USI stands in for it when the record has one.
fn accession_of(c: &Rec) -> String {
    let id = c
        .get(&[K::Accession, K::SpectrumId, K::LibId, K::Usi, K::Db, K::Id])
        .unwrap_or("");
    let usi = c.get(&[K::Usi]).filter(|u| u.starts_with("mzspec:"));
    limit(match usi {
        Some(u) if id.bytes().all(|b| b.is_ascii_digit()) => u,
        _ => id,
    })
}

/// The adduct that ends a name («… M+H», «… [M-H]-», «… [M+Na]+»), or nothing: a real adduct starts with M, a sign and has an element letter («M-3» is not one).
pub(super) fn adduct_in_name(name: &str) -> &str {
    let t = name.split_whitespace().next_back().unwrap_or("");
    let core = t.trim_start_matches('[');
    let b = core.as_bytes();
    let ok = b.len() >= 3
        && b.first() == Some(&b'M')
        && matches!(b.get(1), Some(b'+' | b'-'))
        && b.iter().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'[' | b']' | b'(' | b')' | b'*')
        })
        && b.iter().skip(2).any(u8::is_ascii_uppercase)
        && t.len() != name.trim().len()
        // «4-CHLORO M-CRESOL» ends in a name, not in an adduct
        && (core.contains('(') || crate::compound::is_adduct_word(t));
    if ok {
        t
    } else {
        ""
    }
}

/// Turns a record into a spectrum or counts why not; `msp` = the record comes from the MSP family, where an EI record may not name its ionisation.
pub(super) fn finish(c: &mut Rec, stats: &mut Stats, msp: bool) -> Option<Spectrum> {
    c.take_beside();
    let stated = precursor_of(c);
    let (ri, ei) = (ri_of(c), is_ei(c) || (msp && is_plain_ei(c)));
    // electron ionisation has no precursor: an EI record (or one with a retention index) is kept with precursor 0, meaning «none»
    let none_ok = ei || ri.is_some();
    // a full EI scan can state its molecular ion as the precursor: the EI search reads only the entries with none
    let prec = if ei && full_scan(c).unwrap_or_else(|| is_molecular_ion(c)) {
        0.0
    } else if let Some(p) = stated {
        p
    } else if none_ok {
        0.0
    } else {
        stats.dropped += 1;
        stats.no_prec += 1;
        return None;
    };
    if c.mz.is_empty() {
        stats.dropped += 1;
        stats.no_peaks += 1;
        return None;
    }
    let g = |keys: &[K]| limit(c.get(keys).unwrap_or(""));
    let name = g(&[
        K::Name,
        K::Title,
        K::CompoundName,
        K::ChName,
        K::RecordTitle,
    ]);
    // GNPS writes the adduct only at the end of the name («Caffeine M+H»): the effective adduct is known before the polarity is
    let adduct = c
        .get(&[K::PrecursorType, K::Adduct, K::IonAdduct])
        // the MGF of MS-DIAL names the adduct in `ION`
        .or_else(|| c.get(&[K::Ion]).filter(|v| v.trim_start().starts_with('[')))
        .unwrap_or("");
    let adduct = if adduct.is_empty() {
        adduct_in_name(&name).to_string()
    } else {
        adduct.to_string()
    };
    // an explicit mode or charge field still wins over the adduct
    let pol = pol_from(
        c.get(&[K::IonMode, K::Polarity, K::IonizationMode])
            .unwrap_or(""),
        &adduct,
        c.get(&[K::Charge]).unwrap_or(""),
    );
    let meta = Meta {
        charge: pol::charge(c.get(&[K::Charge]).unwrap_or(""), &adduct, pol),
        name,
        adduct: limit(&adduct),
        ce: energy_of(c),
        instrument: g(&[K::InstrumentType, K::Instrument, K::SourceInstrument]),
        formula: g(&[K::Formula, K::MolFormula, K::MolecularFormula, K::Form]),
        inchikey: inchikey_of(c),
        smiles: g(&[K::Smiles, K::IsomericSmiles]),
        accession: accession_of(c),
        authors: credits_of(c),
        license: g(&[K::License, K::Licence]),
    };
    let rt = rt_minutes(c);
    stats.read += 1;
    stats.cut += c.extra_peaks as u64;
    Some(Spectrum {
        prec,
        pol,
        mz: std::mem::take(&mut c.mz),
        it: std::mem::take(&mut c.it),
        meta,
        rt,
        ri,
        ei: ei || (prec == 0.0 && ri.is_some()),
    })
}
