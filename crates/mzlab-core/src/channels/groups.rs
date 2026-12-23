//! Grouping of the scans into channels: ids, labels, polarity split, DDA merge, ranking and the counting-sort partition.
//! Used only by `Canali::da`.

use std::collections::HashMap;

use super::{wiff, MAX_KEYS};
use crate::idxread::Scan;

/// A group of scans while the channels are being counted.
pub(super) struct Group {
    pub(super) id: String,
    pub(super) level: u8,
    pub(super) n: u32,
    pub(super) rt: (f64, f64),
    pub(super) pol: i8,
    /// Nominal masses of the path (the precursors, one per stage).
    pub(super) path: Vec<i64>,
    pub(super) tag: Option<&'static str>,
    pub(super) etichetta: String,
    pub(super) group: String,
}

pub(super) fn nominal(m: f64) -> i64 {
    m.round_ties_even() as i64
}

/// `MS²`, `MS³`, ...: the level as a superscript.
pub(super) fn apex(level: u8) -> String {
    const SUP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let digits: String = level
        .to_string()
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| SUP[d as usize])
        .collect();
    format!("MS{digits}")
}

/// Nominal masses of the path of an MSn scan: the stages of the filter, else the precursor alone.
pub(super) fn path_of(s: &Scan) -> Vec<i64> {
    match s.path.as_deref() {
        Some(p) if !p.is_empty() => p.iter().map(|x| nominal(x.0)).collect(),
        _ => {
            let p = s.prec(f64::NAN);
            if p.is_nan() {
                Vec::new()
            } else {
                vec![nominal(p)]
            }
        }
    }
}

/// Activation (lower case) and collision energy of the last stage of an MSn scan.
pub(super) fn activation_of(s: &Scan) -> (String, Option<f64>) {
    let last = s.path.as_ref().and_then(|p| p.last());
    let act = s
        .act
        .clone()
        .filter(|a| !a.is_empty())
        .or_else(|| last.map(|l| l.1.clone()))
        .unwrap_or_default()
        .to_lowercase();
    let ce = last
        .map(|l| l.2)
        .or(s.collision_energy)
        .filter(|c| c.is_finite() && *c > 0.0);
    (act, ce)
}

/// The id of the channel a scan belongs to. For an MS2 scan the key of the scan does not name the precursor, the channel does.
pub(super) fn id_ms(s: &Scan, path: &[i64]) -> String {
    if wiff::dipendente(s) {
        return wiff::ID_IDA.into();
    }
    let key = s.key();
    if s.level != 2 || path.is_empty() {
        return format!("ms:{key}");
    }
    let m = path[0];
    match key.rfind(" @") {
        Some(p) => format!("ms:{} {m}{}", &key[..p], &key[p..]),
        None => format!("ms:{key} {m}"),
    }
}

pub(super) fn code_of(s: &Scan) -> Option<&'static str> {
    if s.level <= 1 && s.filter.to_ascii_lowercase().contains(" sim ") {
        return Some("SIM");
    }
    s.kind_name().or_else(|| wiff::sigla(s))
}

pub(super) fn pol_label(pol: i8) -> &'static str {
    match pol {
        1 => "+",
        -1 => "-",
        _ => "",
    }
}

/// More distinct energies than this in the MS2 scans with no precursor: a ramp, one channel.
const MAX_ENERGIES: usize = 8;

/// How the MS2 scans with no precursor (MSe, all-ion) are split: nothing else tells the functions of such a file apart.
#[derive(Clone, Copy, PartialEq)]
enum Energies {
    One,
    /// A few, in turn: a channel each.
    Turns,
    /// The energy changes from scan to scan: no channel is named after one of them.
    Ramp,
}

fn open_ms2(s: &Scan, path: &[i64]) -> bool {
    s.level == 2 && path.is_empty() && !wiff::dipendente(s)
}

fn energy_of(s: &Scan) -> Option<i64> {
    activation_of(s).1.map(|c| c.round() as i64)
}

fn energies(scans: &[Scan]) -> Energies {
    let mut seen: Vec<Option<i64>> = Vec::new();
    for s in scans.iter().filter(|s| s.level == 2) {
        if !open_ms2(s, &path_of(s)) {
            continue;
        }
        let e = energy_of(s);
        if !seen.contains(&e) {
            seen.push(e);
            if seen.len() > MAX_ENERGIES {
                return Energies::Ramp;
            }
        }
    }
    if seen.len() > 1 {
        Energies::Turns
    } else {
        Energies::One
    }
}

/// `ms:ms2 @hcd` and 40 eV: `ms:ms2 @hcd40`, as an MS3 key writes it.
fn with_energy(id: &str, ce: i64) -> String {
    let named = id.rsplit(' ').next().is_some_and(|w| w.starts_with('@'));
    format!("{id}{}{ce}", if named { "" } else { " @" })
}

/// The group a first scan opens; `ce_int` is the energy its label and its group name.
fn new_group(id: String, s: &Scan, path: Vec<i64>, ce_int: Option<i64>) -> Group {
    let act = activation_of(s).0;
    let sigla = code_of(s);
    if id == wiff::ID_IDA {
        return Group {
            id,
            level: s.level,
            n: 0,
            rt: (f64::INFINITY, f64::NEG_INFINITY),
            pol: s.polarity,
            path,
            tag: sigla,
            etichetta: format!("{} IDA", apex(s.level)),
            group: format!("dd|{}|{}", s.level, sigla.unwrap_or_default()),
        };
    }
    let masse = path
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(">");
    let mut label = apex(s.level.max(1));
    if s.level >= 2 && !path.is_empty() {
        label += &format!(
            " {}",
            path.iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join("→")
        );
    }
    if s.level >= 2 && !act.is_empty() {
        label += &format!(
            " @{}{}",
            act.to_uppercase(),
            ce_int.map(|c| c.to_string()).unwrap_or_default()
        );
    }
    // a file with no activation: the energy alone tells the split channels apart
    if let Some(c) = ce_int.filter(|c| act.is_empty() && id.ends_with(&format!(" @{c}"))) {
        label += &format!(" @{c}");
    }
    let cv = crate::idxscan::faims_cv(&s.filter);
    if let Some(v) = cv {
        label += &format!(" CV {v}");
    }
    // the MS1 functions of a Waters file: one channel each, named like the voltages
    let function = crate::scanname::ms1_function(s);
    if let Some(n) = function {
        label += &format!(" function {n}");
    }
    let group = format!(
        "ms|{}|{masse}|{act}|{}|{}|{}",
        s.level,
        ce_int.map(|c| c.to_string()).unwrap_or_default(),
        sigla.unwrap_or(""),
        pol_label(s.polarity)
    ) + &cv.map(|v| format!("|cv{v}")).unwrap_or_default()
        + &function
            .map(|n| format!("|function {n}"))
            .unwrap_or_default();
    Group {
        id,
        level: s.level,
        n: 0,
        rt: (f64::INFINITY, f64::NEG_INFINITY),
        pol: s.polarity,
        path,
        tag: sigla,
        etichetta: label,
        group,
    }
}

/// Groups the scans by channel id and polarity; `di[i]` is the group of scan `i`.
pub(super) fn group(scans: &[Scan]) -> (Vec<Group>, Vec<u32>) {
    let mut groups: Vec<Group> = Vec::new();
    let mut per_id: HashMap<String, u32> = HashMap::new();
    let mut di: Vec<u32> = Vec::with_capacity(scans.len());
    let split = energies(scans);
    for s in scans {
        let path = if s.level >= 2 { path_of(s) } else { Vec::new() };
        let (mut id, mut ce) = (id_ms(s, &path), energy_of(s));
        if split != Energies::One && open_ms2(s, &path) {
            match (split, ce) {
                (Energies::Turns, Some(c)) => id = with_energy(&id, c),
                _ => ce = None,
            }
        }
        let key = format!("{id}\u{1}{}", s.polarity);
        let g = *per_id.entry(key).or_insert_with(|| {
            groups.push(new_group(id, s, path, ce));
            (groups.len() - 1) as u32
        });
        let x = &mut groups[g as usize];
        x.n += 1;
        x.rt = (x.rt.0.min(s.rt), x.rt.1.max(s.rt));
        di.push(g);
    }
    (groups, di)
}

/// The same key in both polarities is two channels: the sign tells them apart.
pub(super) fn split_by_polarity(groups: &mut [Group]) {
    let mut doppi: HashMap<String, u32> = HashMap::new();
    for g in groups.iter() {
        *doppi.entry(g.id.clone()).or_default() += 1;
    }
    for g in groups.iter_mut() {
        if doppi[&g.id] > 1 {
            g.id += match g.pol {
                p if p > 0 => "#+",
                p if p < 0 => "#-",
                _ => "#?",
            };
        }
    }
}

/// Too many keys at a level: one aggregate (DDA). Returns the final groups and `verso[k]`, the final group of group `k`.
pub(super) fn merge_dd(groups: Vec<Group>) -> (Vec<Group>, Vec<u32>) {
    let mut keys: HashMap<u8, usize> = HashMap::new();
    for g in groups
        .iter()
        .filter(|g| g.level >= 2 && !g.id.starts_with("dd:"))
    {
        *keys.entry(g.level).or_default() += 1;
    }
    let mut dd_levels: Vec<u8> = keys
        .iter()
        .filter(|(_, n)| **n > MAX_KEYS)
        .map(|(l, _)| *l)
        .collect();
    crate::sortc::slice_ord(&mut dd_levels);
    let mut finali: Vec<Group> = Vec::new();
    let mut direction: Vec<u32> = vec![0; groups.len()];
    let mut dd_pos: HashMap<u8, u32> = HashMap::new();
    for (k, g) in groups.into_iter().enumerate() {
        if !dd_levels.contains(&g.level) || g.id.starts_with("dd:") {
            finali.push(g);
            direction[k] = (finali.len() - 1) as u32;
            continue;
        }
        let p = *dd_pos.entry(g.level).or_insert_with(|| {
            finali.push(Group {
                id: format!("dd:{}", g.level),
                level: g.level,
                n: 0,
                rt: (f64::INFINITY, f64::NEG_INFINITY),
                pol: g.pol,
                path: Vec::new(),
                tag: Some("DDA"),
                etichetta: format!("{} DDA", apex(g.level)),
                group: format!("dd|{}", g.level),
            });
            (finali.len() - 1) as u32
        });
        let d = &mut finali[p as usize];
        d.n += g.n;
        d.rt = (d.rt.0.min(g.rt.0), d.rt.1.max(g.rt.1));
        if d.pol != g.pol {
            d.pol = 0;
        }
        direction[k] = p;
    }
    (finali, direction)
}

/// Order: level, then the most populated, then the id. Returns `rango` (groups in order) and `pos_di[g]`, the rank of group `g`.
pub(super) fn sort(finali: &[Group]) -> (Vec<u32>, Vec<u32>) {
    let mut rank: Vec<u32> = (0..finali.len() as u32).collect();
    crate::sortc::slice_by(&mut rank, |a, b| {
        let (x, y) = (&finali[*a as usize], &finali[*b as usize]);
        x.level
            .cmp(&y.level)
            .then(y.n.cmp(&x.n))
            .then_with(|| x.id.cmp(&y.id))
    });
    let mut pos_di = vec![0u32; finali.len()];
    for (r, g) in rank.iter().enumerate() {
        pos_di[*g as usize] = r as u32;
    }
    (rank, pos_di)
}

/// The partition of the scans: a counting sort by rank, file order inside each channel. Returns the slice starts and the scan indices.
pub(super) fn partiziona(
    n_scan: usize,
    finali: &[Group],
    rank: &[u32],
    pos_di: &[u32],
    di: &[u32],
    direction: &[u32],
) -> (Vec<u32>, Vec<u32>) {
    let mut start = vec![0u32; finali.len() + 1];
    for (r, g) in rank.iter().enumerate() {
        start[r + 1] = start[r] + finali[*g as usize].n;
    }
    let mut riempiti = start.clone();
    let mut scan_ids = vec![0u32; n_scan];
    for (i, g) in di.iter().enumerate() {
        let r = pos_di[direction[*g as usize] as usize] as usize;
        scan_ids[riempiti[r] as usize] = i as u32;
        riempiti[r] += 1;
    }
    (start, scan_ids)
}
