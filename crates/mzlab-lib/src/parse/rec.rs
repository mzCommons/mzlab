//! The record being parsed (known fields in a fixed array, peaks) and its conversion to a `Spectrum`; used by `Parser` only.

use super::ident::build_meta;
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
    Ccs = "ccs", CollisionCrossSection = "collisioncrosssection",
    Name = "name", Title = "title", CompoundName = "compoundname", ChName = "chname", RecordTitle = "recordtitle",
    CollisionEnergy = "collisionenergy", Ce = "ce", InstrumentType = "instrumenttype", Instrument = "instrument",
    Formula = "formula", MolFormula = "molformula", MolecularFormula = "molecularformula",
    InchiKey = "inchikey", InchiKeySmiles = "inchikeysmiles", InchiAux = "inchiaux", Inchi = "inchi", SourceInstrument = "sourceinstrument", Smiles = "smiles", IsomericSmiles = "isomericsmiles",
    Accession = "accession", SpectrumId = "spectrumid", LibId = "libid", Usi = "usi", Db = "db#", Id = "id",
    Authors = "authors", Author = "author", Pi = "pi", DataCollector = "datacollector", Copyright = "copyright", Publication = "publication", License = "license", Licence = "licence",
    RtInSeconds = "rtinseconds", RetentionTime = "retentiontime", Rt = "rt", RtInMinutes = "rtinminutes",
    RetentionTimeMin = "retentiontimemin",
    Ri = "ri", RetentionIndex = "retentionindex", Kovats = "kovats", KovatsRi = "kovatsri", KovatsRetentionIndex = "kovatsretentionindex", ColumnName = "columnname",
    Ionization = "ionization", IonizationType = "ionizationtype", Ionisation = "ionisation", SpectrumType = "spectrumtype", MsLevel = "mslevel", IsolationWindow = "isolationwindow", ScanWindow = "scanwindow",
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
            half_peaks: 0,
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
    /// `Num Peaks` / `PK$NUM_PEAK` of the record, and the pairs read as the first two numbers of a line.
    pub(super) stated: usize,
    pairs: usize,
    pub(super) half_peaks: usize,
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
        (self.stated, self.pairs, self.half_peaks) = (0, 0, 0);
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
    pub(super) fn peaks_text(
        &mut self,
        line: &str,
        mode: CommaMode,
        ev: &mut CommaEvidence,
        stats: &mut Stats,
    ) {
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
            // «100,5 10,2» or «100.5 1,234.5»: clean 2-token comma segments use CommaMode; everything else falls back to main's reader.
            if let Some((m, i)) = comma_peak_pair(seg, mode, ev, stats) {
                self.pairs += 1;
                self.peak(m, i);
                continue;
            }
            let b = seg.as_bytes();
            let mut pos = 0;
            let comma = seg.split_whitespace().count() == 2 && decimal_comma(b);
            match (
                find_number_c(b, &mut pos, comma),
                find_number_c(b, &mut pos, comma),
            ) {
                (Some((_, m)), Some((_, i))) => {
                    self.pairs += 1;
                    self.peak(m, i);
                }
                (Some(_), None)
                    // Only count a clean single-number segment (e.g. a record cut mid-peak «150.2»).
                    if seg.split_whitespace().count() == 1
                        && seg.trim().trim_end_matches(')').parse::<f64>().is_ok() =>
                {
                    self.half_peaks += 1;
                }
                _ => {}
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
fn precursor_of(
    c: &Rec,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut Stats,
) -> Option<f64> {
    [K::PrecursorMz, K::Precursor, K::PrecursorSlash, K::PepMass]
        .iter()
        .filter_map(|k| c.get(&[*k]))
        .map(|raw| parse_float_noted(raw, mode, ev, stats))
        .find(|p| p.is_finite() && *p > 0.0)
}

/// The retention time of a record in minutes: minute keys as they are (a trailing «s»/«sec» unit means seconds), «rtinseconds» (MGF) divided by 60.
pub(super) fn rt_minutes(
    c: &Rec,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut Stats,
) -> Option<f64> {
    let secs = parse_float_noted(c.get(&[K::RtInSeconds]).unwrap_or(""), mode, ev, stats);
    if secs.is_finite() && secs >= 0.0 {
        return Some(secs / 60.0);
    }
    let raw = c.get(&[K::RetentionTime, K::Rt, K::RtInMinutes, K::RetentionTimeMin])?;
    let v = parse_float_noted(raw, mode, ev, stats);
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
pub(super) fn ri_of(
    c: &Rec,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut Stats,
) -> Option<f64> {
    if c.get(&[K::ColumnName]).is_some_and(is_polar_column) {
        return None;
    }
    let raw = stated_index(c)?;
    let of = |col: &str| {
        raw.split_whitespace().find_map(|t| {
            let (k, v) = t.split_once('=')?;
            k.eq_ignore_ascii_case(col).then_some(v)
        })
    };
    let chosen = of("SemiStdNP").or_else(|| of("StdNP")).unwrap_or(raw);
    let v = parse_float_noted(chosen, mode, ev, stats);
    (v.is_finite() && v > 0.0 && v < 20_000.0).then_some(v)
}

/// The retention index field of a record, as written.
fn stated_index(c: &Rec) -> Option<&str> {
    c.get(&[
        K::Ri,
        K::RetentionIndex,
        K::Kovats,
        K::KovatsRi,
        K::KovatsRetentionIndex,
    ])
}

/// An index above zero on any column, polar ones too: only GC has one, so it says what the record is even when the index cannot be compared.
fn has_index(c: &Rec, mode: CommaMode) -> bool {
    stated_index(c).is_some_and(|raw| {
        raw.split_whitespace().any(|t| {
            let v = parse_float_with(t.rsplit('=').next().unwrap_or(t), mode).0;
            v > 0.0 && v < 20_000.0
        })
    })
}

/// The record says its compound has no retention time (`RETENTIONTIME: -1`): an index next to it is an estimate, not a measure. Most records of the MS-DIAL
/// GC-MS kit are so, and their n-alkanes, 100 times the carbon number by definition, are 150 to 310 units off (#7490).
fn never_timed(c: &Rec, mode: CommaMode) -> bool {
    c.get(&[K::RetentionTime, K::Rt, K::RtInMinutes, K::RetentionTimeMin])
        .is_some_and(|v| parse_float_with(v, mode).0 < 0.0)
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
/// A record with no ionisation field can say it in its comments, as MoNA does: `"ionization=Electron Impact (EI)"`.
pub(super) fn is_ei(c: &Rec) -> bool {
    let names_ei = |v: &str| {
        v.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == "ei")
    };
    let field = c.get(&[
        K::Ionization,
        K::IonizationType,
        K::Ionisation,
        K::SpectrumType,
    ]);
    if field.is_some_and(|v| {
        let v = v.to_ascii_lowercase();
        v.contains("electron") || names_ei(&v)
    }) {
        return true;
    }
    if c.has(K::Ionization) || c.has(K::IonizationType) || c.has(K::Ionisation) {
        return false;
    }
    let comments = c.get(&[K::Comments]).unwrap_or("").to_ascii_lowercase();
    comments
        .split_once("\"ionization=")
        .and_then(|(_, rest)| rest.split('"').next())
        .is_some_and(|v| {
            // «electron capture» is another source, its spectra do not compare with EI ones
            v.contains("electron impact") || v.contains("electron ioni") || names_ei(v)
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
        && pol::adduct_in_name(c.get(&[K::Name]).unwrap_or("")).is_empty()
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
pub(crate) fn is_placeholder(v: &str) -> bool {
    let v = v.trim();
    ["", "N/A", "NA", "NULL", "NONE", "UNKNOWN", "0"]
        .iter()
        .any(|p| v.eq_ignore_ascii_case(p))
}

/// Turns a record into a spectrum or counts why not; `msp` = the record comes from the MSP family, where an EI record may not name its ionisation.
pub(super) fn finish(
    c: &mut Rec,
    stats: &mut Stats,
    msp: bool,
    mode: CommaMode,
    ev: &mut CommaEvidence,
) -> Option<Spectrum> {
    c.take_beside();
    let stated = precursor_of(c, mode, ev, stats);
    let (stated_ri, ei) = (
        ri_of(c, mode, ev, stats),
        is_ei(c) || (msp && is_plain_ei(c)),
    );
    let ri = stated_ri.filter(|_| !never_timed(c, mode));
    // electron ionisation has no precursor: an EI record (or one with a retention index) is kept with precursor 0, meaning «none»
    let indexed = has_index(c, mode);
    let none_ok = ei || indexed;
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
    let raw_add = c
        .get(&[K::PrecursorType, K::Adduct, K::IonAdduct])
        .or_else(|| c.get(&[K::Ion]).filter(|v| v.trim_start().starts_with('[')))
        .unwrap_or("");
    let adduct = if raw_add.is_empty() {
        pol::adduct_in_name(&name).to_string()
    } else {
        raw_add.to_string()
    };
    let (pol, charge, conflict) = pol::pol_and_charge(
        c.get(&[K::IonMode, K::Polarity, K::IonizationMode])
            .unwrap_or(""),
        &adduct,
        c.get(&[K::Charge]).unwrap_or(""),
    );
    stats.charge_conflict += u64::from(conflict);
    stats.count_mismatch += u64::from(!c.extra_peaks && c.stated > 0 && c.mz.len() != c.stated);
    let meta = build_meta(c, with_ccs(c, name), &adduct, charge);
    let rt = rt_minutes(c, mode, ev, stats);
    stats.read += 1;
    stats.cut += c.extra_peaks as u64;
    stats.half_peak += c.half_peaks as u64;
    Some(Spectrum {
        prec,
        pol,
        mz: std::mem::take(&mut c.mz),
        it: std::mem::take(&mut c.it),
        meta,
        rt,
        ri,
        ei: ei || (prec == 0.0 && indexed),
        isolation: scan_range(c.get(&[K::IsolationWindow]), c.get(&[K::ScanWindow])),
    })
}

/// Keep the CCS in the name annotation already understood by library readers.
fn with_ccs(c: &Rec, mut name: String) -> String {
    let raw = c.get(&[K::Ccs, K::CollisionCrossSection]);
    if let Some(value) = raw.and_then(crate::matchres::ccs_value) {
        let tag = format!(" [CCS={value}]");
        if !name.contains("[CCS=") && name.len() + tag.len() <= MAX_FIELD_BYTES {
            name.push_str(&tag);
        }
    }
    name
}
