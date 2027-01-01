//! The methods of the frames of an ion-mobility run (`IMSFrameMeth.xml`): what every frame of one method shares. The frames themselves are read in
//! `ims.rs`.

use std::collections::HashMap;

use crate::agilent::scan::strip_comments;

/// What a method of `IMSFrameMeth.xml` says of its frames.
#[derive(Clone, Default)]
pub(super) struct Method {
    /// Milliseconds of a drift bin.
    pub(super) period: f64,
    pub(super) polarity: Option<i32>,
    pub(super) calibration: f64,
    pub(super) energy: Option<f64>,
    /// Flight times of the first and last point a frame can hold, in nanoseconds, when the method fragments with no ion selected (All Ions).
    pub(super) span: Option<(f64, f64)>,
    /// The gate opened many times in a frame and nothing took the packets apart: a bin is not a drift time.
    pub(super) multiplexed: bool,
}

pub(super) fn methods(xml: &str) -> HashMap<i64, Method> {
    let clean = strip_comments(xml);
    let parts = clean.split("<FrameMethod ").skip(1);
    let of = |part: &str| {
        let id = part.split('"').nth(1)?.trim().parse().ok()?;
        let num = |tag: &str| -> Option<f64> {
            let v = part.split_once(&format!("<{tag}>"))?.1;
            v.split('<').next()?.trim().parse().ok()
        };
        let m = Method {
            period: num("FrameDtPeriod").filter(|v| v.is_finite() && *v > 0.0)?,
            polarity: num("IonPolarity").map(|v| v as i32),
            calibration: num("DefMassCalId").unwrap_or(1.0),
            // a ramp of energies over the drift time has no single value
            multiplexed: num("ImsGateMode") == Some(2.0) && num("ImsMuxProcessing") == Some(1.0),
            energy: num("FragEnergy").filter(|_| num("FragEnergyMode") != Some(2.0)),
            // FragOpMode: 4 non-selective, 8 high and low in turn; a selective one (2) isolates an ion
            span: num("FrameMsXPeriod")
                .filter(|_| matches!(num("FragOpMode"), Some(m) if m == 4.0 || m == 8.0))
                .zip(num("MinMsBin").zip(num("MaxMsBin")))
                .map(|(w, (a, b))| (a * w, b * w))
                .filter(|&(a, b)| a > 0.0 && b > a && b.is_finite()),
        };
        Some((id, m))
    };
    parts.filter_map(of).collect()
}
