use super::*;

#[test]
fn drive_types_of_windows() {
    for fixed in [3, 6] {
        assert_eq!(classify_drive(fixed), Volume::Local, "type {fixed}");
    }
    // unknown, no root, removable, remote, optical, and any number a later Windows adds
    for away in [0, 1, 2, 4, 5, 7, 99] {
        assert_eq!(classify_drive(away), Volume::Away, "type {away}");
    }
}

#[test]
fn a_local_disk_is_always_mapped() {
    for slice in [true, false] {
        assert_eq!(choose(Volume::Local, 1 << 40, 0, slice), Way::Map);
    }
}

#[test]
fn a_lost_disk_is_never_under_a_map_when_it_can_be_avoided() {
    // positioned reads need no copy, however big the file
    assert_eq!(choose(Volume::Away, 1 << 40, 0, false), Way::Reads);
    // a parser needs a slice: a copy while it fits the budget
    assert_eq!(choose(Volume::Away, 100, 100, true), Way::Heap);
    // above the budget the map stays (the one case left uncovered)
    assert_eq!(choose(Volume::Away, 101, 100, true), Way::Map);
}

#[test]
fn unix_never_leaves_the_map() {
    #[cfg(not(windows))]
    assert_eq!(volume_of(Path::new("/tmp/x")), Volume::Local);
}
