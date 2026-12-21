//! A member of a call read through the page's `read(member, offset, length) -> Uint8Array` callback, for the modules that open a `.wiff` by sector without the sessions of
//! the readers (`wiffwrite`, `sciexmetodo`): the small reads are served from the last block read.
use js_sys::Function;
use mzlab_core::idxread::ReadAt;
use wasm_bindgen::prelude::*;

/// Bytes fetched from JS at once for the small reads.
const AHEAD: usize = 256 << 10;

/// Member `i` of the call, read through `read`; the small reads are served from the last block read.
pub(crate) struct JsMember {
    read: Function,
    i: u32,
    dim: u64,
    start: u64,
    block: Vec<u8>,
}

fn fetch(read: &Function, i: u32, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
    let bad = || mzlab_core::Error::new("error.badIndex");
    let v = read
        .call3(
            &JsValue::NULL,
            &i.into(),
            &(off as f64).into(),
            &(buf.len() as f64).into(),
        )
        .map_err(|_| bad())?;
    let a: js_sys::Uint8Array = v.dyn_into().map_err(|_| bad())?;
    if a.length() as usize != buf.len() {
        return Err(bad());
    }
    a.copy_to(buf);
    Ok(())
}

impl ReadAt for JsMember {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let inside =
            off >= self.start && off + buf.len() as u64 <= self.start + self.block.len() as u64;
        if !inside {
            let n = self.dim.saturating_sub(off).min(AHEAD as u64) as usize;
            if buf.len() >= AHEAD || n < buf.len() {
                return fetch(&self.read, self.i, off, buf);
            }
            self.block.resize(n, 0);
            if let Err(e) = fetch(&self.read, self.i, off, &mut self.block) {
                self.block.clear();
                return Err(e);
            }
            self.start = off;
        }
        let from = (off - self.start) as usize;
        buf.copy_from_slice(&self.block[from..from + buf.len()]);
        Ok(())
    }
}

/// Member `i` of the call, `dim` bytes long.
pub(crate) fn member(read: &Function, i: u32, dim: u64) -> JsMember {
    JsMember {
        read: read.clone(),
        i,
        dim,
        start: 0,
        block: Vec::new(),
    }
}
