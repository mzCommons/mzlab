//! Publication check. Compare every restored byte to the original slim build before advertising it.
use mzlab_lib::io::{FileIo, Sink, Source};
use std::fs::File;

struct Compare(FileIo);
impl Sink for Compare {
    fn write_at(&mut self, off: u64, bytes: &[u8]) -> mzlab_lib::Result<()> {
        let mut expected = vec![0; bytes.len()];
        self.0.read_at(off, &mut expected)?;
        if expected != bytes {
            return Err(mzlab_lib::Error::corrupt("transport mismatch"));
        }
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let packed = FileIo::new(File::open(args.next().ok_or("missing transport")?)?);
    let slim = FileIo::new(File::open(args.next().ok_or("missing original")?)?);
    let hash = args.next().ok_or("missing slim hash")?;
    let size = slim.len();
    mzlab_lib::transport::restore(&packed, &mut Compare(slim), size, &hash)?;
    Ok(())
}
