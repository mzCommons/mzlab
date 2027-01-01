//! The scan window of the older method layout, on streams built here with invented masses.

use super::window;

fn stream(start: f64, stop: f64) -> Vec<u8> {
    let mut d = vec![0u8; 72];
    d[36..44].copy_from_slice(&start.to_le_bytes());
    d[44..52].copy_from_slice(&stop.to_le_bytes());
    d
}

#[test]
fn the_window_goes_from_the_first_start_to_the_last_stop() {
    let (low, high) = (stream(120.0, 310.0), stream(305.0, 1550.0));
    assert_eq!(window(&low, &high), Some([120.0, 1550.0]));
    assert_eq!(window(&low, &low), Some([120.0, 310.0]));
}

#[test]
fn offsets_other_layouts_and_nonsense_give_no_window() {
    let offsets = stream(0.0, 2.0);
    assert_eq!(window(&offsets, &stream(1.0, 3.0)), None);
    assert_eq!(window(&stream(400.0, 400.0), &stream(400.0, 400.0)), None);
    let long = vec![0u8; 296];
    assert_eq!(window(&long, &long), None);
    assert_eq!(window(&[], &[]), None);
}
