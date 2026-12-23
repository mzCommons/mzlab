//! The frames of an Agilent ion-mobility `.d` against the mutations of the shared bench of `mzlab-core`: no panic, hang or allocation out of proportion to
//! the folder. Synthetic folder only.
#![cfg(feature = "agilent")]

mod common_ims;
#[path = "../../mzlab-core/tests/robustness/mod.rs"]
mod robustness;

use mzlab_core::readers::Limits;
use robustness::*;

#[global_allocator]
static ALLOCATORE: Counter = Counter;

/// Open, index, every frame and its trace, the mzML writer: the keys of the errors met.
fn read_all(m: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut l = match mzlab_lettori::open(fileset(m), &Limits::sito()) {
        Ok(l) => l,
        Err(e) => return vec![e.key.to_string()],
    };
    let n = l.index(0).map_or(0, <[_]>::len);
    let mut keys: Vec<String> = (0..n)
        .filter_map(|k| l.scan(0, k).err())
        .map(|e| e.key.to_string())
        .collect();
    let w = mzlab_core::readers_mzml::write(l.as_mut(), 0, Vec::new(), &mut |_, _| {});
    keys.extend(w.err().map(|e| e.key.to_string()));
    keys
}

#[test]
fn damaged_frames_never_break_the_reader() {
    let seed = common_ims::folder(&common_ims::frames(), 1);
    assert!(read_all(&seed).is_empty());
    let (cases, failures) = corri(&seed, &vec![false; seed.len()], read_all);
    assert!(cases > 100, "{cases}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
