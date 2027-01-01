//! The single-field CCS calibration of a 6560 run, `AcqData/OverrideImsCal.xml` (`docs/agenti/agilent-ims.md`):
//! `t = TFix + Beta CCS sqrt(m_ion / (m_ion + m_gas)) / z`, `t` the drift time in ms.

use crate::ccs::{Curve, Gas};

use super::super::scan::strip_comments;

/// The curve of the run, from `OverrideImsCal.xml` (`calibration`) and the gases its frame `methods` name. A file that cannot be used is said in `notes`.
pub(super) fn of_run(
    calibration: Option<&[u8]>,
    methods: &[u8],
    notes: &mut Vec<String>,
) -> Option<Curve> {
    let methods = String::from_utf8_lossy(methods);
    let gases = methods
        .split("<ImsGas>")
        .skip(1)
        .filter_map(|v| Some(v.split('<').next()?.trim()));
    let xml = String::from_utf8_lossy(calibration?);
    curve(&xml, gases).unwrap_or_else(|why| {
        notes.push(format!("OverrideImsCal.xml: no CCS, {why}"));
        None
    })
}

/// The calibration of the folder as the curve of `ccs::Curve`; `Ok(None)` when the file has none, `Err` with the reason when it cannot be used.
/// `gases` are the drift gases the frame methods name.
fn curve<'a>(
    xml: &str,
    gases: impl Iterator<Item = &'a str>,
) -> Result<Option<Curve>, &'static str> {
    let clean = strip_comments(xml);
    // a cut copy could end in the middle of a number
    if !clean.contains("</OverrideImsCalibration>") {
        return Err("the file is cut");
    }
    let Some((_, rest)) = clean.split_once("<SingleFieldCcsCalibration>") else {
        return Ok(None);
    };
    let Some((part, _)) = rest.split_once("</SingleFieldCcsCalibration>") else {
        return Err("the calibration has no end");
    };
    let (gas, mass, tfix, beta) = values(part)?;
    // `ccs::Curve` takes the reduced mass with nitrogen
    let nitrogen = Gas::default().mass;
    if (mass - nitrogen).abs() > 0.1 {
        return Err("the drift gas is not nitrogen");
    }
    let mut gases = gases;
    if gases.any(|g| !g.eq_ignore_ascii_case(gas)) {
        return Err("the run has another drift gas than the calibration");
    }
    if beta <= 0.0 {
        return Err("Beta is not positive");
    }
    Ok(Some(Curve {
        coefficient: libm::sqrt(nitrogen) / beta,
        exponent: 1.0,
        t0: -tfix,
    }))
}

/// The drift gas, its mass, TFix and Beta of the single-field section.
fn values(part: &str) -> Result<(&str, f64, f64, f64), &'static str> {
    let text = |tag: &str| -> Option<(&str, &str)> {
        let v = part.split_once(&format!("<{tag}"))?.1;
        let (attributes, v) = v.split_once('>')?;
        Some((attributes, v.split_once(&format!("</{tag}>"))?.0.trim()))
    };
    let num = |tag: &str| text(tag)?.1.parse::<f64>().ok().filter(|v| v.is_finite());
    let Some((attributes, gas)) = text("DriftGas") else {
        return Err("no drift gas");
    };
    let mass = attributes
        .split_once("mass=\"")
        .and_then(|(_, v)| v.split('"').next()?.parse::<f64>().ok());
    let (Some(mass), Some(tfix), Some(beta)) = (mass, num("TFix"), num("Beta")) else {
        return Err("no gas mass, TFix or Beta");
    };
    Ok((gas, mass, tfix, beta))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn file(gas: &str, mass: &str, tfix: &str, beta: &str) -> String {
        format!(
            "<OverrideImsCalibration><FileVersion>1</FileVersion><SingleFieldCcsCalibration><DriftGas mass=\"{mass}\">{gas}</DriftGas>\
             <TFix>{tfix}</TFix><Beta>{beta}</Beta></SingleFieldCcsCalibration></OverrideImsCalibration>"
        )
    }

    fn read(xml: &str) -> Result<Option<Curve>, &'static str> {
        curve(xml, ["N2"].into_iter())
    }

    #[test]
    fn the_single_field_equation() {
        let c = read(&file("N2", "28.006148", "-0.5", "0.125"))
            .unwrap()
            .unwrap();
        // (t - TFix) / Beta * z * sqrt((m + gas) / m), worked out apart: t = 24.5 ms, m/z 500, one charge
        let one = c.ccs(24.5, 500.0, 1).unwrap();
        assert!(
            (one - 200.0 * (528.006148_f64 / 500.0).sqrt()).abs() < 1e-2,
            "{one}"
        );
        // twice the charge at half the m/z is the same ion mass and twice the CCS
        assert!((c.ccs(24.5, 250.0, 2).unwrap() - 2.0 * one).abs() < 1e-9);
    }

    #[test]
    fn a_file_without_a_calibration_gives_none() {
        let xml = "<OverrideImsCalibration><FileVersion>1</FileVersion></OverrideImsCalibration>";
        assert_eq!(read(xml), Ok(None));
    }

    #[test]
    fn a_file_that_cannot_be_used_says_why() {
        let good = file("N2", "28.006148", "-0.5", "0.125");
        for bad in [
            good[..good.len() - 30].to_string(),
            file("He", "4.0026", "-0.5", "0.125"),
            file("N2", "28.006148", "-0.5", "0"),
            file("N2", "28.006148", "x", "0.125"),
            file("N2", "", "-0.5", "0.125"),
        ] {
            assert!(read(&bad).is_err(), "{bad}");
        }
        // a run in another gas than the calibration
        assert!(curve(&good, ["N2", "Ar"].into_iter()).is_err());
        // methods that name no gas do not argue
        assert!(curve(&good, std::iter::empty()).unwrap().is_some());
    }
}
