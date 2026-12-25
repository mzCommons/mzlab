//! The name of the instrument in the log of a sample.

use super::{field, find_ci};

/// What follows the kind of device in the record of the instrument: `Mass Spectrometer:`, or `MassSpectrometer:` as SCIEX OS writes it for a
/// Triple Quad 7500.
pub(super) fn after_kind(rec: &str) -> Option<&str> {
    ["Mass Spectrometer:", "MassSpectrometer:"]
        .iter()
        .find_map(|k| rec.strip_prefix(k))
}

/// The model in the record of the instrument: its `Component ID`, or the name in `Mass Spectrometer:NAME:0:` where the component is only described
/// («Quadrupole LC/MS/MS Mass Spectr», «5500+ MASS SPECTROMETER»), as some firmware does.
pub(super) fn model_of(rec: &str) -> Option<&str> {
    let id = field(rec, "Component ID:");
    let described = id.is_none_or(|m| find_ci(m.as_bytes(), b"mass spectr").is_some());
    let named = || {
        let name = after_kind(rec)?.split([':', ',']).next()?;
        Some(name.trim()).filter(|n| !n.is_empty())
    };
    if described {
        named().or(id)
    } else {
        id
    }
}
