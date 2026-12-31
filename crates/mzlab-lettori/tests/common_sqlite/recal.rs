//! The recalibration beside a timsTOF or a BAF run (`calibration.sqlite`), with invented values.
use super::{db_rows, V};

const STATES: &str = "CREATE TABLE CalibrationState (Id INTEGER PRIMARY KEY, Key TEXT, DateTime DATETIME, Source TEXT, HasFrameCalibrators INTEGER)";
const CLOCK: &str = "CREATE TABLE DigitizerConstants (CalibrationState INTEGER, DigitizerTimebase REAL, DigitizerDelay REAL)";
const LAWS: &str = "CREATE TABLE FrameMzCalibration (CalibrationState INTEGER, Id INTEGER, ModelType INTEGER, C0, C1, C2, C3, C4, C5, C6, C7, C8, C9, C10)";
const OF_FRAMES: &str = "CREATE TABLE FrameMzCalibrationMapping (CalibrationState INTEGER, FrameId INTEGER, FrameMzCalibrationId INTEGER)";
const RAMPS: &str = "CREATE TABLE TimsCalibration (CalibrationState INTEGER, Id INTEGER, ModelType INTEGER, C0, C1, C2, C3, C4, C5, C6, C7, C8, C9)";
const RAMP_OF: &str = "CREATE TABLE TimsCalibrationMapping (CalibrationState INTEGER, FrameId INTEGER, TimsCalibrationId INTEGER)";

/// A state for each of `shifts`: the masses of the run of `pasef.rs` less `shift` in the frames `1..=frames`, two frames to a law, and its mobility constants
/// with `C6` greater by `shift`.
pub fn file(shifts: &[f64], frames: i64) -> Vec<u8> {
    file_of(
        [18502.75, 0.125, 280.6435408329972, 150581.44261048065],
        shifts,
        frames,
    )
}

/// The same over another law: the delay, the step, `C0` and `C1`.
pub fn file_of([delay, step, c0, c1]: [f64; 4], shifts: &[f64], frames: i64) -> Vec<u8> {
    let mut t: [Vec<Vec<V>>; 6] = Default::default();
    for (id, &shift) in (1i64..).zip(shifts) {
        let (i, r) = (V::I, V::R);
        t[0].push(vec![
            V::N,
            V::T("k"),
            V::T("2026-02-03"),
            V::T("Invented"),
            i(1),
        ]);
        t[1].push(vec![i(id), r(step), r(delay)]);
        for f in 1..=frames {
            if f % 2 == 1 {
                let law = [c0, c1, 0.0, c0, 0.0, 1.0, 1e5];
                let mut row = vec![i(id), i(f), i(2)];
                row.extend(law.map(r));
                row.extend([i(1), r(shift), V::N, V::N]);
                t[2].push(row);
            }
            t[3].push(vec![i(id), i(f), i(f - (f + 1) % 2)]);
            t[5].push(vec![i(id), i(f), i(7)]);
        }
        let mut c = super::pasef::TIMS;
        c[6] += shift;
        t[4].push([i(id), i(7), i(2)].into_iter().chain(c.map(r)).collect());
    }
    let [a, b, c, d, e, f] = t;
    db_rows(&[
        ("CalibrationState", STATES, a),
        ("DigitizerConstants", CLOCK, b),
        ("FrameMzCalibration", LAWS, c),
        ("FrameMzCalibrationMapping", OF_FRAMES, d),
        ("TimsCalibration", RAMPS, e),
        ("TimsCalibrationMapping", RAMP_OF, f),
    ])
}

/// One FT-ICR state: a law of `mode` with `[c1, c2, c3]` for the frames `1..=frames`, and no digitizer constants, as DataAnalysis writes it.
pub fn file_ft(mode: i64, [c1, c2, c3]: [f64; 3], frames: i64) -> Vec<u8> {
    let (i, r) = (V::I, V::R);
    let state = vec![V::N, V::T("k"), V::T("2026-02-03"), V::T("Invented"), i(1)];
    let mut row = vec![i(1), i(1), i(mode)];
    row.extend([mode as f64, c1, c2, c3, 7e4, 1e6, 4e6].map(r));
    row.extend([V::N, V::N, V::N, V::N]);
    let of_frames = (1..=frames).map(|f| vec![i(1), i(f), i(1)]).collect();
    db_rows(&[
        ("CalibrationState", STATES, vec![state]),
        ("DigitizerConstants", CLOCK, vec![]),
        ("FrameMzCalibration", LAWS, vec![row]),
        ("FrameMzCalibrationMapping", OF_FRAMES, of_frames),
    ])
}
