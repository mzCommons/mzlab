//! The detector delay of `file convert` (`--dad-delay auto|MIN`, the short form of `--set conv.dad_delay=VALUE`): the value checked before the run
//! (exit 2), the delay applied read back from the record of the run (`dad_delay` of `convert/1`, one stderr line per file), and the hint of a
//! conversion that left the UV trace on its own clock while it disagrees with the MS (`dad_delay::decide` with `auto`, told, never applied).
//! The same hint says that the UV spectra stay out of the file when `conv.dad` is off.

use std::path::Path;

use mzlab_core::dad_delay::{self, DadDelay};
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{ChromatogramEntry, Reader};
use mzlab_core::readers_mzml::Conversion;

use crate::convert_report::Item;

/// `Err` (a usage error) when a `conv.dad_delay` setting is not off, auto or minutes.
pub(crate) fn check_sets(sets: &[String]) -> Result<(), String> {
    for s in sets {
        if let Some(v) = s.strip_prefix("conv.dad_delay=")
            && DadDelay::parse(v).is_none()
        {
            return Err(format!(
                "--dad-delay {v}: expected auto, off or signed minutes"
            ));
        }
    }
    Ok(())
}

/// The delay applied to the input `label` (JSON of `dad_delay::Applied`), from the note of its file in the record of the run.
pub(crate) fn dad_delay_of(run: &mzlab_core::flow::Run, label: &str) -> Option<Box<str>> {
    let note = run
        .activities
        .iter()
        .flat_map(|a| &a.files)
        .find(|(n, _)| n == label)?;
    let mut o = mzlab_core::json::Out::default();
    mzlab_core::json::write_value(&mut o, note.1.get("dad_delay")?);
    Some(o.0.into())
}

/// One stderr line per input with the spectrum-type decision (from the note of its file, so a file taken from the cache says it too), and one per
/// input that had a delay asked for: what was applied and on what evidence.
pub(crate) fn spectrum_lines(items: &[Item]) -> String {
    let mut out = String::new();
    for i in items {
        if let Item::Done {
            input,
            spectrum_type,
            dad_delay,
            ..
        } = i
        {
            if let Some(t) = spectrum_type {
                out += &format!("spectrum type: {input}: {t}\n");
            }
            if let Some(d) = dad_delay {
                out += &format!("dad delay: {input}: {d}\n");
            }
        }
    }
    out
}

/// The decisions of a conversion that go into the record of the run: the spectrum-type text and the detector delay applied (`dad_delay` JSON).
pub(crate) struct Decided(pub String, pub Option<String>);

/// The `dad_delay` of the plan's parameters (`DadDelay::Off` when absent), or `err.conv.dadDelay`.
pub(crate) fn of_params(
    params: &[(String, mzlab_core::json::Value)],
) -> mzlab_core::Result<DadDelay> {
    match params.iter().find(|p| p.0 == "dad_delay") {
        Some((_, v)) => dad_delay::parse_param(v.str().unwrap_or("")),
        None => Ok(DadDelay::Off),
    }
}

/// Decides the delay of the sample once, before the write (the file and the record carry the same one); with none asked, the hint.
pub(crate) fn decide(
    conv: &mut Conversion,
    path: &Path,
    l: &mut dyn Reader,
    c: usize,
) -> mzlab_core::Result<()> {
    conv.delay = conv.delay_choice(l, c)?;
    if conv.opz.dad_delay == DadDelay::Off
        && let Some(t) = hint(path, l, c)
    {
        crate::said::say(&t);
    }
    if !conv.opz.dad
        && let Some(t) = uv_left_out(path, l, c)
    {
        crate::said::say(&t);
    }
    Ok(())
}

/// The note of a conversion that leaves the UV spectra out (`conv.dad` off): how many there are and the option that writes them; nothing when the
/// sample has no UV trace or no matrix behind it. Their total stays in the file as a chromatogram.
pub(crate) fn uv_left_out(path: &Path, l: &mut dyn Reader, c: usize) -> Option<String> {
    let traced = |e: &ChromatogramEntry| e.tipo == ChromKind::Pda;
    if !l.chromatograms(c).ok()?.iter().any(traced) {
        return None;
    }
    let n = l.dad_data(c).ok()??.time_min.len();
    (n > 0).then(|| {
        format!(
            "note: {}: {n} UV (DAD) spectra not written: --set conv.dad=true adds them",
            path.display()
        )
    })
}

/// The hint of a conversion without `--dad-delay`: when the sample has a UV trace and a UV peak matches the TIC at a delay other than 0, a note that
/// names the delay and the option; nothing otherwise. The file is not changed.
pub(crate) fn hint(path: &Path, l: &mut dyn Reader, c: usize) -> Option<String> {
    let a = dad_delay::decide(DadDelay::Auto, l, c).ok()??;
    (a.source == "auto" && a.min != 0.0).then(|| {
        format!(
            "note: {}: the UV (DAD) trace and the MS disagree by {} min ({} peaks, correlation {}); times kept as acquired: --dad-delay auto moves the UV onto the MS clock (`mzlab-cli dad delay FILE` shows the estimate)",
            path.display(),
            a.min,
            a.peaks,
            a.corr
        )
    })
}
