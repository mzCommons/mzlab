#![cfg(feature = "thermo")]
//! A disk block of zeros inside a large profile (a hole in a copy) decodes without error and only loses its values: the read says it is in part. Built
//! files only (`mzlab_rawsynth::set`, invented numbers).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Losses, Member, Reader};

fn open(bytes: Vec<u8>) -> Box<dyn Reader> {
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito()).unwrap()
}

/// Points above zero in the profile of the first scan.
fn filled(run: &mut dyn Reader) -> usize {
    let profile = run.scan_profile(0, 0).unwrap().unwrap();
    profile.intensity.iter().filter(|v| **v > 0.0).count()
}

#[test]
fn a_zeroed_block_inside_a_profile_is_said() {
    let mut bytes = mzlab_rawsynth::set::long_profile().bytes;
    let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(bytes.clone())).unwrap();
    let e = &raw.scan_index[0];
    let block = ((raw.data_addr + e.offset) as usize).next_multiple_of(4096) + 4096;
    assert!(block + 4096 <= (raw.data_addr + e.offset) as usize + e.data_size as usize);
    let mut sound = open(bytes.clone());
    let whole = filled(sound.as_mut());
    assert_eq!(sound.losses(0).unwrap(), Losses::complete(2));
    bytes[block..block + 4096].fill(0);
    let mut run = open(bytes);
    assert!(filled(run.as_mut()) < whole);
    let lost = run.losses(0).unwrap();
    assert_eq!(
        (lost.lost(), lost.cause, lost.partial()),
        (0, Losses::RAW_ZEROED, true)
    );
}

#[test]
fn the_zeros_trap_profiles_often_store_are_not_a_loss() {
    for blank in [&[true][..], &[true; 20][..]] {
        let mut run = open(mzlab_rawsynth::set::long_traps(blank).bytes);
        let n = blank.len() + 1;
        (0..n).for_each(|k| drop(run.scan(0, k).unwrap()));
        assert_eq!(run.losses(0).unwrap(), Losses::complete(n), "{blank:?}");
    }
}

#[test]
fn a_rare_zeroed_block_in_trap_profiles_is_said() {
    let mut blank = [false; 30];
    blank[14] = true;
    let mut run = open(mzlab_rawsynth::set::long_traps(&blank).bytes);
    (0..31).for_each(|k| drop(run.scan(0, k).unwrap()));
    let lost = run.losses(0).unwrap();
    assert_eq!((lost.cause, lost.partial()), (Losses::RAW_ZEROED, true));
}
