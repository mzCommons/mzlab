//! Synthetic Thermo `.raw` files for the tests and the speed benches: invented numbers, written from scratch in the layout the reader of `mzlab-lettori` reads.
//! One writer instead of a copy of the layout in every test. Dev-only: the product, the site and the `.wasm` modules never depend on it.
//! Every file gets a valid head checksum (Adler-32 at byte 148) unless the caller asks for another value ([`Checksum`]).

mod bytes;
pub mod checksum;
mod event;
mod head;
mod packet;
pub mod set;
pub mod tsq;
mod writer;

pub use checksum::Checksum;
pub use event::{Event, Precursor};
pub use event::{EVENT_LEN, PREAMBLE_V64};
pub use head::{header, HEADER_LEN};
pub use packet::{FtPacket, Orbitrap, Profile, ProfileChunk, Window, WIDE_MZ};
pub use writer::{Analog, IndexRow, Instrument, MsTail, MsWriter, Pda, RawWriter, COUNTS_PER_AU};

/// An index offset past the end of every synthetic file: an entry that points nowhere.
pub const PAST_THE_END: u64 = 0x7fff_0000;
