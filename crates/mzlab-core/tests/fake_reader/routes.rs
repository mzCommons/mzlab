//! Shared: the routes of a fake reader, from its index in memory.

use std::io::Cursor;

use mzlab_core::idxread::Index;
use mzlab_core::routes::Routes;
use mzlab_core::{mzidx, upload};

use super::Finto;

pub fn routes(l: &mut Finto) -> Routes<Vec<u8>> {
    let p = upload::prepare_reader(l, 0, &[], "x.raw").unwrap();
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, l, 0, &mut out, mzidx::DEFAULT_BUDGET).unwrap();
    let b = out.into_inner();
    let size = b.len() as u64;
    Routes::new(Index::open(b, size).unwrap())
}
