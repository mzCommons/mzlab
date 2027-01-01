//! Bytes in and out of JavaScript: the writer in blocks and the reader of an index file.

use crate::blocks::BLOCK;
use js_sys::{Function, Uint8Array};
use mzlab_core::idxread::ReadAt;
use std::io::Write;
use wasm_bindgen::prelude::*;

/// Sends what is written to JS in blocks: `sink(Uint8Array)`; the page keeps the pieces as Blob parts (outside the WASM memory).
pub(crate) struct BlockWriter {
    pub(crate) sink: Function,
    pub(crate) buf: Vec<u8>,
}

impl BlockWriter {
    /// A writer into `sink`; `again`: an empty block first, on which the page empties what it kept (`Conversion::write_whole`).
    pub(crate) fn start(sink: &Function, again: bool) -> mzlab_core::Result<BlockWriter> {
        if again {
            sink.call1(&JsValue::NULL, &Uint8Array::new_with_length(0))
                .map_err(|_| mzlab_core::Error::new("err.file.mzmlWrite"))?;
        }
        Ok(BlockWriter {
            sink: sink.clone(),
            buf: Vec::new(),
        })
    }

    fn flush_block(&mut self) -> std::io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let a = Uint8Array::from(&self.buf[..]);
        self.sink
            .call1(&JsValue::NULL, &a)
            .map_err(|_| std::io::Error::other("sink failed"))?;
        self.buf.clear();
        Ok(())
    }
}

impl Write for BlockWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        if self.buf.len() >= BLOCK {
            self.flush_block()?;
        }
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.flush_block()
    }
}

/// Bytes of the index file asked to JS: `read(offset, length) -> Uint8Array`.
pub(crate) struct JsReader {
    pub(crate) read: Function,
}

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        // a read of the file the page holds: the index reads turn it into `error.badIndex` themselves (`idxread::index_bytes`)
        let len = buf.len();
        let bad = || mzlab_core::idxread::read_error(off, len);
        let v = self
            .read
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|_| bad())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| bad())?;
        if a.length() as usize != buf.len() {
            return Err(bad());
        }
        a.copy_to(buf);
        Ok(())
    }
}
