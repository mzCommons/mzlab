//! One file out of a `.zip` of a public record without the whole archive (docs/agenti/public-link.md): the directory first (`publink::Look`), then the bytes of the files chosen,
//! inflated as they come by the code of `file unzip`, with its checks of size and CRC.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::pack_read::FileSink;
use mzlab_core::publink::{Look, Record, Remote};
use mzlab_core::zipread::{extract, Far};

use super::{lost, Net};

/// Bytes read and thrown away rather than asked for in a new request.
const SKIP: u64 = 1 << 20;
/// A connection lost in the middle is taken up again from the byte it stopped at, this many times in a row.
const AGAIN: usize = 3;

/// The record of what is inside the `.zip` that `r` lists as `name`.
pub fn look(net: &dyn Net, r: &Record, name: &str) -> Result<Record> {
    let known = r.pick(&[name.to_string()])?.remove(0).bytes();
    let mut look = Look::new(r, name, known)?;
    if known.is_none() {
        let len = net.size(look.url())?;
        look = Look::new(r, name, len)?;
    }
    while let Some((from, n)) = look.ask()? {
        let mut body = Vec::new();
        let url = look.url().to_string();
        let answer = net.from(&url, from)?;
        let read = answer.take(n).read_to_end(&mut body);
        read.map_err(|e| lost(&url, &e))?;
        look.take(body)?;
    }
    Ok(look.record())
}

/// The archive read forward over one connection, a new one for a jump.
struct Remotely<'a> {
    net: &'a dyn Net,
    url: &'a str,
    body: Option<Box<dyn Read>>,
    at: u64,
}

impl Remotely<'_> {
    fn part(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let fail = |e: std::io::Error| lost(self.url, &e);
        let near = off >= self.at && off - self.at <= SKIP;
        let mut body = match self.body.take().filter(|_| near) {
            Some(b) => b,
            None => {
                self.at = off;
                self.net.from(self.url, off)?
            }
        };
        let skip = off - self.at;
        let gone = std::io::copy(&mut (&mut body).take(skip), &mut std::io::sink());
        if gone.map_err(fail)? < skip {
            return Err(fail(std::io::ErrorKind::UnexpectedEof.into()));
        }
        body.read_exact(buf).map_err(fail)?;
        self.at = off + buf.len() as u64;
        self.body = Some(body);
        Ok(())
    }
}

impl ReadAt for Remotely<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        for _ in 1..AGAIN {
            match self.part(off, buf) {
                Err(e) if e.key == "err.publink.net" => {}
                other => return other,
            }
        }
        self.part(off, buf)
    }
}

/// The sink with the bytes counted and the stop sign read at each block.
struct Told<'a> {
    sink: &'a mut dyn FileSink,
    stop: &'a AtomicBool,
    on: &'a mut dyn FnMut(u64),
}

impl FileSink for Told<'_> {
    fn exists(&mut self, path: &str) -> Result<bool> {
        self.sink.exists(path)
    }
    fn begin(&mut self, path: &str) -> Result<()> {
        self.sink.begin(path)
    }
    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(Error::new("err.publink.cancelled"));
        }
        self.sink.write(bytes)?;
        (self.on)(bytes.len() as u64);
        Ok(())
    }
    fn end(&mut self, keep: bool) -> Result<()> {
        self.sink.end(keep)
    }
}

/// `files`, all of one archive, in the order they lie in it.
pub(super) fn save(
    net: &dyn Net,
    far: &Far,
    files: &[&Remote],
    sink: &mut dyn FileSink,
    stop: &AtomicBool,
    on: &mut dyn FnMut(u64),
) -> Result<()> {
    let Some(first) = files.first() else {
        return Ok(());
    };
    let mut picks: Vec<_> = files
        .iter()
        .filter_map(|f| Some((far.entries.get(f.entry?)?, f.path.as_str())))
        .collect();
    picks.sort_by_key(|(e, _)| e.offset);
    let (url, body) = (first.url.as_str(), None);
    let mut src = Remotely {
        net,
        url,
        body,
        at: 0,
    };
    let mut told = Told { sink, stop, on };
    for (e, path) in picks {
        extract(&mut src, far.len, e, path, &mut told)?;
    }
    Ok(())
}
