use super::*;

/// Invented: a window 20 bins wide of 2 m/z each at 100, and the same at 300.
const TEXT: &str =
    "[SONAR#1]\r\nStart M/Z=100.0\r\nCalibration=100,-10,0,10\r\nCalibration=300,90,100,110\r\n";

#[test]
fn the_window_of_the_positions() {
    let cal = calibration(TEXT).unwrap();
    assert_eq!(cal, [[100.0, -10.0, 10.0], [300.0, 90.0, 110.0]]);
    let w = window(cal, 50).unwrap();
    assert_eq!(
        (w.low, w.high, w.width, w.positions),
        (80.0, 218.0, 40.0, 50)
    );
}

#[test]
fn a_calibration_that_gives_no_window_is_none() {
    assert_eq!(calibration("Calibration=100,-10,0,10\r\n"), None);
    assert_eq!(
        calibration("Calibration=100,x,0,10\r\nCalibration=300,90,100,110\r\n"),
        None
    );
    let cal = calibration(TEXT).unwrap();
    assert_eq!(window(cal, 0), None);
    // the same bins for both masses, and masses that go down
    assert_eq!(window([cal[0], [300.0, -10.0, 10.0]], 50), None);
    assert_eq!(window([cal[0], [50.0, 90.0, 110.0]], 50), None);
}
