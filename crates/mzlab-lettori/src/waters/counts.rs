//! What two sources of the same count of a folder do not agree on, as notices of `open`: the channels of a SIR/MRM function (`_FUNCTNS.INF` against the records per scan of
//! the IDX, and scans with fewer records than the others), the functions (`_extern.inf` against `_FUNCTNS.INF`), scans past a DAT cut short, an IDX cut short and a
//! missing `_HEADER.TXT`.
//! Nothing is guessed: the notice names what is absent. `losses` counts the scans of the index that are not read, with the key of the cause (`Reader::losses`).

use super::inf::{Extern, WatersHeader};
use super::load::Fun;
use super::reader::WatersReader;
use mzlab_core::readers::{Losses, MEMBER_MISSING, RECORD_WIDTH, TRUNCATED, WATERS_DAMAGED};

const KEY: &str = "meta.notDecoded";

/// Scans of the index past the end of a DAT cut short (the rows of a function without its DAT are a missing member, not a cut).
pub(super) fn cut(funs: &[Fun]) -> usize {
    funs.iter().filter(|f| f.dat.is_some()).map(|f| f.cut).sum()
}

/// Scans of a damaged block of the index of function `f`.
fn holes(f: &Fun) -> usize {
    f.righe.iter().filter(|r| r.hole()).count()
}

/// The account of sample `c`: the scans not read (`tally`), and what is said of the ones that are read: a settings file cut short, no calibration.
pub(super) fn losses(l: &WatersReader, c: usize, n: usize, damaged: usize) -> Losses {
    let cut = l.ext.cut || l.funs.iter().any(|f| f.side_lost);
    let header = l.c.search("_HEADER.TXT").map(|_| &l.testata);
    tally(&l.funs, c, n, damaged)
        .with_settings_cut(cut)
        .with_no_calibration(no_calibration(&l.funs, header))
}

/// The scans of sample `c` the index lists and the `n` read: past the end of a DAT cut short, of a function without its DAT, of one whose record
/// width is not decoded, and the `damaged` ones (scans with a record no acquisition writes, functions past a cut `_FUNCTNS.INF`) with the rows of a
/// damaged block of an index, of the functions left out whole and the damaged scans of the channels. The cause is the one of the most scans (the first of that order on a tie).
/// The scans of a SIR/MRM function make chromatograms, not spectra: a folder without mass spectra counts them as cycles, read ones included.
fn tally(funs: &[Fun], c: usize, n: usize, damaged: usize) -> Losses {
    if c != 0 {
        return Losses::complete(n);
    }
    // every row of a function without its DAT lies past its (empty) end: `cut` holds the ones `cuts` set to 0 records
    let rows = |f: &Fun| f.cut + f.righe.iter().filter(|r| r.count > 0).count();
    let gone = funs.iter().filter(|f| f.dat.is_none()).map(rows).sum();
    let width = funs.iter().filter(|f| f.dat.is_some() && !f.decoded());
    // an IDX cut short loses at least the scan of its cut row, or the records the DAT holds past its last row
    let idx_cut = funs.iter().filter(|f| f.idx_cut).count();
    let parts = [
        (cut(funs) + idx_cut, TRUNCATED),
        (gone, MEMBER_MISSING),
        (width.map(rows).sum(), RECORD_WIDTH),
        (
            damaged
                + funs
                    .iter()
                    .map(|f| f.left_out.unwrap_or(0) + f.bad_visits + holes(f))
                    .sum::<usize>(),
            WATERS_DAMAGED,
        ),
    ];
    let lost: usize = parts.iter().map(|p| p.0).sum();
    let cause = parts
        .iter()
        .rev()
        .max_by_key(|p| p.0)
        .map_or(TRUNCATED, |p| p.1);
    let has_spectra = funs
        .iter()
        .any(|f| f.f.scanning() && (rows(f) > 0 || f.idx_cut || f.left_out.is_some()));
    if !has_spectra && lost > 0 && funs.iter().any(|f| f.f.mirato()) {
        let read: usize = funs
            .iter()
            .filter(|f| f.f.mirato() && f.dat.is_some() && f.decoded())
            .map(|f| f.righe.iter().filter(|r| r.count > 0).count() - f.bad_visits)
            .sum();
        return Losses::of(read + lost, read, cause).in_cycles();
    }
    Losses::of(n + lost, n, cause)
}

/// What the channel counts of a SIR/MRM function do not agree on: scans of the index with fewer records than the others, and the channels of `_FUNCTNS.INF`
/// against the records per scan of the index (two sources of the same number).
fn channel_notes(f: &Fun) -> Vec<String> {
    let rows: Vec<_> = f.righe.iter().filter(|r| r.count > 0).collect();
    let n = rows.iter().map(|r| r.count as usize).max().unwrap_or(0);
    let (k, short) = (
        f.f.indice,
        rows.iter().filter(|r| (r.count as usize) < n).count(),
    );
    let mut v = Vec::new();
    if short > 0 {
        v.push(format!(
            "function {k}: {short} of {} scans with fewer than {n} channels",
            rows.len()
        ));
    }
    let chans = f.f.channels();
    let inf = chans.len();
    if n > 0 && inf != n {
        v.push(format!(
            "function {k}: {inf} channels in _FUNCTNS.INF, {n} in _FUNC{k:03}.IDX"
        ));
    }
    // a blank end of the record: every transition has a product
    // the Q3 slot of a SIR function means nothing
    let sir = f.f.sir();
    let no_q3 = chans
        .iter()
        .filter(|c| !sir && c.0 > 0.0 && c.1 == 0.0)
        .count();
    if no_q3 > 0 && n > 0 {
        v.push(format!(
            "function {k}: {no_q3} channels without Q3 in _FUNCTNS.INF"
        ));
    }
    let bad_mz = chans
        .iter()
        .filter(|&&(q1, q3, _)| {
            !q1.is_finite() || q1 < 0.5 || (!sir && (!q3.is_finite() || (q3 != 0.0 && q3 < 0.5)))
        })
        .count();
    if bad_mz > 0 {
        v.push(format!(
            "function {k}: {bad_mz} channels with invalid m/z in _FUNCTNS.INF"
        ));
    }
    v
}

/// Whether the run has lost the calibration of a function read as spectra: no `_HEADER.TXT`, or one of a calibrated run without that function's line
/// (missing or unreadable). A header with zero bytes is taken as of a calibrated run.
/// An instrument never calibrated writes a header with no `Cal Function` line, no `Cal Date` and no coefficient: nothing is lost there.
fn no_calibration(funs: &[Fun], header: Option<&WatersHeader>) -> bool {
    header.is_none_or(was_calibrated) && funs.iter().any(|f| lacks_line(f, header))
}

/// Whether `header` says the instrument was calibrated.
fn was_calibrated(header: &WatersHeader) -> bool {
    let coefficient = |v: &str| {
        v.split(',')
            .any(|c| c.trim().parse::<f64>().is_ok_and(|x| x != 0.0))
    };
    header.zeroed
        || header.get("Cal Date").is_some()
        || header
            .entries
            .iter()
            .any(|(k, _)| k.starts_with("Cal Function"))
        || ["Cal MS1 Static", "Cal MS2 Static"]
            .iter()
            .any(|k| header.get(k).is_some_and(coefficient))
}

/// Function `f` has scans stored as measured, and no `Cal Function` line that can be read to calibrate them with (a lone `0` is one: no calibration).
/// Any other lone number is a line cut after its first coefficient.
fn lacks_line(f: &Fun, header: Option<&WatersHeader>) -> bool {
    let line = format!("Cal Function {}", f.f.indice);
    f.cod.is_some()
        && f.righe.iter().any(|r| r.count > 0 && !r.calibrated())
        && !header.is_some_and(|h| {
            h.tarature.contains_key(&f.f.indice)
                || h.get(&line).is_some_and(|v| v.trim() == "0")
        })
}

/// The scanning functions without their line in `header`: MassLynx writes one for each function, so the header was cut at the end of a line.
fn uncalibrated(funs: &[Fun], header: &WatersHeader) -> Vec<String> {
    funs.iter()
        .filter(|f| lacks_line(f, Some(header)))
        .map(|f| f.f.indice)
        .map(|k| {
            format!("function {k}: no calibration line in _HEADER.TXT that can be read, m/z without the calibration polynomial")
        })
        .collect()
}

/// The notices of folder `name`, as (key, where).
pub(super) fn notes(
    name: &str,
    funs: &[Fun],
    ext: &Extern,
    header: Option<&WatersHeader>,
) -> Vec<(String, String)> {
    let mut v: Vec<String> = funs
        .iter()
        .filter(|f| f.f.mirato())
        .flat_map(channel_notes)
        .collect();
    // scans of the index past the end of a DAT cut short are not read: how many, and in which function
    v.extend(
        funs.iter()
            .filter(|f| f.cut > 0 && f.dat.is_some())
            .map(|f| {
                let k = f.f.indice;
                format!(
                    "function {k}: {} of {} scans past the end of _FUNC{k:03}.DAT",
                    f.cut,
                    f.righe.len()
                )
            }),
    );
    // a damaged block of the IDX: the rows around it are read
    v.extend(funs.iter().filter(|f| holes(f) > 0).map(|f| {
        let k = f.f.indice;
        format!(
            "function {k}: {} of {} scans damaged in _FUNC{k:03}.IDX, left out",
            holes(f),
            f.righe.len()
        )
    }));
    // an IDX cut short: its whole rows are read, the scans past them are not in the folder any more
    v.extend(funs.iter().filter(|f| f.idx_cut).map(|f| {
        let k = f.f.indice;
        format!(
            "function {k}: _FUNC{k:03}.IDX cut short, {} whole scans read, the rest left out",
            f.righe.len()
        )
    }));
    // a function `_extern.inf` describes past the end of `_FUNCTNS.INF` is named; it has no data to read
    let past: Vec<String> = ext
        .funzioni
        .keys()
        .filter(|&&k| k as usize > funs.len())
        .map(u32::to_string)
        .collect();
    if !past.is_empty() {
        v.push(format!(
            "function {} in _extern.inf, {} in _FUNCTNS.INF",
            past.join(", "),
            funs.len()
        ));
    }
    // without `_HEADER.TXT` there is no calibration polynomial: the m/z of a scanning function are the uncalibrated ones of the DAT
    if header.is_none() && funs.iter().any(|f| f.cod.is_some()) {
        v.push("_HEADER.TXT missing: m/z without the calibration polynomial".into());
    }
    v.extend(header.map_or(Vec::new(), |h| uncalibrated(funs, h)));
    let cal = header.and_then(super::temperature::calibrated_at);
    v.extend(funs.iter().filter_map(|f| super::temperature::note(f, cal)));
    let mut out: Vec<(String, String)> = v
        .into_iter()
        .map(|a| (KEY.to_string(), format!("{name}: {a}")))
        .collect();
    out.extend(
        funs.iter()
            .flat_map(|f| super::idx::mark_notes(name, f.f.indice, &f.righe)),
    );
    // SONAR stores its quadrupole positions as drift bins: its functions are read summed over them
    if funs.iter().any(|f| f.ext.sonar) {
        out.push((
            KEY.to_string(),
            format!("{name}: SONAR quadrupole position"),
        ));
    }
    out
}
