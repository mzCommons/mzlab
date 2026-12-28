//! The samples of one file that has traces and no scans: each keeps its own list of traces while the others are open. A Chromeleon backup of invented numbers.
#![cfg(feature = "tutte")]

use common_traces::*;
use mzlab_core::idxread::Index;
use mzlab_core::lr::{file_entry, open_items, Sample};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_core::{layout::Layout, mzidx, readers_mzml, upload};

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common;
mod common_traces;
mod common_yep;

/// What the page asks of sample `c`: its row, its items, and each trace with its points. `alone`: with nothing kept of the samples read before.
fn answers(c: usize, alone: bool) -> Vec<String> {
    let b = cmbx();
    let mut set = FileSet {
        members: vec![Member {
            name: "layout.cmbx".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let members = upload::impronte(&mut set).unwrap();
    let mut l = mzlab_lettori::open(set, &Limits::sito()).unwrap();
    let table = upload::prepare_reader(&mut *l, c, &members, "layout.cmbx").unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    mzidx::build_reader(&table.table, &mut *l, c, &mut bytes, 1 << 20).unwrap();
    let bytes = bytes.into_inner();
    let size = bytes.len() as u64;
    let mut idx = Index::open(bytes, size).unwrap();
    if alone {
        idx.layout = Layout::default();
    }
    let shell = readers_mzml::guscio(&mut *l, c).unwrap();
    let size = shell.len() as u64;
    let mut m = Mzml::new(shell, size);
    let mut said = vec![file_entry(&mut idx, &mut m, "layout.mzML", size).unwrap()];
    let items = open_items(&mut idx, &mut m, "layout.mzML", &Sample::default()).unwrap();
    said.extend(items.into_iter().map(|i| i.info));
    for t in idx.layout.chromatograms(&mut m, 0).unwrap().iter() {
        said.push(format!("{}: {:?}", t.id, m.chromatogram(t)));
    }
    said
}

#[test]
fn a_sample_of_traces_answers_the_same_with_the_other_sample_open() {
    let own = [answers(0, true), answers(1, true)];
    assert_ne!(own[0], own[1]);
    for c in [0, 1, 0] {
        assert_eq!(answers(c, false), own[c], "sample {c}");
    }
}
