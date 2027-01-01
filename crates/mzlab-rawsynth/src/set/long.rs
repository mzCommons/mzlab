//! Profiles that fill several disk blocks, for the tests of a zeroed block (not in [`files`]). Invented numbers.

use super::*;

/// A full scan with one profile chunk of 6000 points, all zeros or all above zero.
fn long_scan(blank: bool, trap: bool) -> FtPacket {
    let mut long = profile_scan(0.0);
    if trap {
        (long.centroids, long.resolutions, long.noise) = (Vec::new(), Vec::new(), Vec::new());
    }
    if let Some(p) = &mut long.profile {
        let value = |i: u32| if blank { 0.0 } else { 1.0 + (i % 97) as f32 };
        p.chunks = vec![p.chunk_at(&CAL, 300.0, 3000, (0..6000).map(value).collect())];
    }
    long
}

/// A long profile full scan, then an ordinary one.
pub fn long_profile() -> SetFile {
    let scans = [
        (long_scan(false, false), full(true)),
        (profile_scan(0.5), full(true)),
    ];
    file(
        "long_profile.raw",
        "a long profile",
        EXPLORIS,
        &scans,
        |_| {},
    )
}

/// A long ion trap profile (packet kind 19) per item of `blank`, all zeros where it is true, then an ordinary full scan. This kind stores its zeros,
/// so a healthy run of it may hold blocks of zeros.
pub fn long_traps(blank: &[bool]) -> SetFile {
    let mut scans: Vec<_> = blank
        .iter()
        .map(|&b| (long_scan(b, true), full(true)))
        .collect();
    scans.push((profile_scan(0.5), full(true)));
    file(
        "long_trap.raw",
        "long trap profiles",
        EXPLORIS,
        &scans,
        |_| {},
    )
}
