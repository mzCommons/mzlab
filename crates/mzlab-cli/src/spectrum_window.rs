//! The scans of a time window as one spectrum: what they agree on (precursor, charge, energy, activation) for `spectrum export` and `spectrum match`, and the
//! note of `spectrum get` when a window mixes the product ions of several precursors.

use mzlab_core::error::{Error, Result};
use mzlab_core::hrroutes::precursor_tol;
use mzlab_core::idxread::Scan;
use mzlab_core::iteminfo::hr_profile;
use mzlab_core::json::{parse, round, Out, Value};

use crate::extract::Sample;
use crate::Outcome;

/// The distance under which two stated precursors are the same one: isolation centres of a unit-resolution file, or of a high-resolution one.
fn same(s: &Sample) -> f64 {
    if hr_profile(&s.routes.idx.scans, false, true).on {
        0.02
    } else {
        0.6
    }
}

/// The scans of `level` between `lo` and `hi`, of the precursor the request names if any.
fn scans(s: &Sample, level: u8, (lo, hi): (f64, f64)) -> Vec<(usize, &Scan)> {
    let hr = hr_profile(&s.routes.idx.scans, level == 1, true);
    let tol = s
        .precursor
        .filter(|_| hr.on)
        .map_or(0.6, |p| precursor_tol(p, hr.ppm));
    let all = s.routes.idx.scans.iter().enumerate();
    all.filter(|(_, c)| c.level == level && c.rt >= lo && c.rt <= hi)
        .filter(|(_, c)| super::pol::reads(s, c.polarity))
        .filter(|(_, c)| match s.precursor {
            Some(p) if level > 1 => c.precursor.is_some_and(|x| (x - p).abs() <= tol),
            _ => true,
        })
        .collect()
}

/// The distinct precursors of `list`, in order of time.
fn precursors(list: &[(usize, &Scan)], tol: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for p in list.iter().filter_map(|(_, c)| c.precursor) {
        if !out.iter().any(|x| (x - p).abs() <= tol) {
            out.push(p);
        }
    }
    out
}

/// At most eight precursors as text.
fn named(p: &[f64]) -> String {
    let mut t: Vec<String> = p.iter().take(8).map(f64::to_string).collect();
    if p.len() > 8 {
        t.push("...".into());
    }
    t.join(", ")
}

/// The stderr line of a window whose scans have several precursors: their product ions are averaged together.
pub(super) fn note(s: &Sample, level: u8, window: (f64, f64)) -> String {
    if level < 2 {
        return String::new();
    }
    let p = precursors(&scans(s, level, window), same(s));
    if p.len() < 2 {
        return String::new();
    }
    let text = crate::error_text::warning(&crate::convert::Notice {
        key: "warn.scan.precursors",
        params: vec![("n", p.len().to_string()), ("precursors", named(&p))],
    });
    format!("warning: {text}\n")
}

/// The value every scan of the window states, `None` when they differ or one lacks it.
fn agreed<T: PartialEq>(list: &[(usize, &Scan)], f: impl Fn(&Scan) -> Option<T>) -> Option<T> {
    let v = f(list.first()?.1)?;
    list.iter()
        .all(|(_, c)| f(c).as_ref() == Some(&v))
        .then_some(v)
}

/// The spectrum document (`spectrum export --spectrum`) of the mean of a window. The scan is the range `first-last`, the time the middle of the scans read.
pub(super) fn document(
    s: &mut Sample,
    level: u8,
    window: (f64, f64),
    pairs: &[(&'static str, String)],
) -> Result<String> {
    let text = super::answer(s, &super::query(pairs), level)?;
    let list = scans(s, level, window);
    let none = || {
        Error::new("err.scan.unknown").with(
            "id",
            format!(
                "between {} and {} min at MS level {level}",
                window.0, window.1
            ),
        )
    };
    let (first, last) = (
        list.first().ok_or_else(none)?,
        list.last().ok_or_else(none)?,
    );
    let prec = precursors(&list, same(s));
    if level > 1 && prec.len() > 1 {
        return Err(Error::new("err.scan.precursors").with("precursors", named(&prec)));
    }
    let v = parse(text.as_bytes())?;
    let nums = |k: &str| -> Vec<f64> {
        let a = v.get(k).map_or(&[][..], Value::arr);
        a.iter().filter_map(Value::f64).collect()
    };
    let mut o = Out::default();
    o.raw("{\"mz\":").floats(&nums("mz"));
    o.raw(",\"it\":").floats(&nums("y"));
    let prec = prec.first().copied().filter(|_| level > 1);
    o.raw(",\"prec\":").opt(prec);
    o.raw(",\"rt\":").num(
        s.routes
            .idx
            .stated((round(first.1.rt, 4) + round(last.1.rt, 4)) / 2.0),
    );
    let (a, b) = (first.1.number(first.0), last.1.number(last.0));
    let range = if a == b {
        a.to_string()
    } else {
        format!("{a}-{b}")
    };
    o.raw(",\"sid\":").str(&range);
    o.raw(",\"file\":").str(&s.name);
    o.raw(",\"polarity\":")
        .int(agreed(&list, |c| Some(i64::from(c.polarity))).unwrap_or(0));
    if let Some(z) = agreed(&list, |c| c.charge) {
        o.raw(",\"charge\":").int(z);
    }
    o.raw(",\"ce\":").opt(agreed(&list, |c| c.collision_energy));
    if s.routes.nce() {
        o.raw(",\"nce\":true");
    }
    o.raw(",\"act\":")
        .str(&agreed(&list, |c| c.act.clone()).unwrap_or_default());
    o.raw(super::export_cmd::ei_member(s));
    Ok(o.raw("}").0.clone())
}

/// The members of a `spectrum/1` head that a later `spectrum export --spectrum` or `match` needs: the scans of a window (`first-last`), the polarity and
/// charge every scan read states alike, and electron ionisation.
pub(super) fn facts(s: &mut Sample, level: u8, sid: Option<usize>, window: (f64, f64)) -> String {
    let list = match sid {
        Some(i) => vec![(i, &s.routes.idx.scans[i])],
        None => scans(s, level, window),
    };
    let mut out = String::new();
    if let (None, Some(a), Some(b)) = (sid, list.first(), list.last()) {
        let (a, b) = (a.1.number(a.0), b.1.number(b.0));
        let range = if a == b {
            a.to_string()
        } else {
            format!("{a}-{b}")
        };
        out = format!(",\"scans\":\"{range}\"");
    }
    if let Some(p) = agreed(&list, |c| Some(c.polarity).filter(|p| *p != 0)) {
        out += &format!(",\"polarity\":{p}");
    }
    if let Some(z) = agreed(&list, |c| c.charge) {
        out += &format!(",\"charge\":{z}");
    }
    out + super::export_cmd::ei_member(s)
}

/// The document of `--spectrum` with its peaks as `mz` and `it`. The one `spectrum get` writes (`points`) is rewritten, with the scan time and the precursor its
/// evidence names; a JSON with no peak list is refused, because an empty spectrum would answer «no compound».
pub(super) fn peak_doc(text: String) -> std::result::Result<String, Outcome> {
    let Ok(v) = parse(text.as_bytes()) else {
        return Ok(text); // the caller names the JSON error
    };
    let list = |k: &str| matches!(v.get(k), Some(Value::Arr(_)));
    if list("mz") && list("it") {
        return Ok(text);
    }
    let Some(peaks) = crate::plain::peaks_in::of_doc(&v) else {
        return Err(Outcome::fail(
            "--spectrum: this JSON is not a mass spectrum: it needs `mz` and `it`, or `points`",
        )
        .with_hint("`mzlab-cli spectrum get FILE --scan N` writes one"));
    };
    let (mz, it): (Vec<f64>, Vec<f64>) = peaks.into_iter().unzip();
    let evidence = v.get("evidence");
    let asked = |k: &str| -> Option<f64> {
        let q = evidence?.get("query")?.str()?;
        let mut pairs = q.split('&').filter_map(|p| p.split_once('='));
        pairs.find(|(n, _)| *n == k)?.1.parse().ok()
    };
    let scan_rt = || evidence?.get("scan")?.get("rt_min")?.f64();
    // `--peak auto`: the window asked is the range searched, the spectrum is that of the apex
    let apex_rt = || evidence?.get("peak")?.get("apex")?.get("rt_min")?.f64();
    let middle = || Some((asked("rt0")? + asked("rt1")?) / 2.0);
    let stated = |k: &str| v.get(k).and_then(Value::f64);
    let mut o = Out::default();
    o.raw("{\"mz\":").floats(&mz).raw(",\"it\":").floats(&it);
    o.raw(",\"prec\":")
        .opt(stated("prec").or_else(|| asked("precursor")));
    o.raw(",\"rt\":").opt(
        stated("rt")
            .or_else(apex_rt)
            .or_else(scan_rt)
            .or_else(middle),
    );
    o.raw(",\"polarity\":").opt(stated("polarity"));
    if let Some(z) = stated("charge") {
        o.raw(",\"charge\":").num(z);
    }
    if v.get("ei").and_then(Value::bool) == Some(true) {
        o.raw(",\"ei\":true");
    }
    let file = v.get("file").and_then(Value::str).unwrap_or("");
    o.raw(",\"file\":").str(file);
    let scan_no = || Some(evidence?.get("scan")?.get("scan_no")?.f64()?.to_string());
    let scans = || Some(v.get("scans")?.str()?.to_string());
    if let Some(n) = scan_no().or_else(scans) {
        o.raw(",\"sid\":").str(&n);
    }
    Ok(o.raw("}").0.clone())
}
