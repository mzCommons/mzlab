//! Synthetic Thermo `.raw` files for the tests and the speed benches: invented numbers, written from scratch in the layout of real
//! instrument files: `tools/raw_layout_check.py` walks a real and a synthetic file with the same rules (#5895).
//! One writer instead of a copy of the layout in every test. Dev-only: the product, the site and the `.wasm` modules never depend on it.
//! Every file gets a valid head checksum (Adler-32 at byte 148) unless the caller asks for another value ([`Checksum`]).

mod bytes;
mod channel;
pub mod checksum;
mod event;
mod first;
mod head;
mod index;
mod logs;
mod packet;
pub mod set;
mod trap;
pub mod tsq;
mod writer;

pub use channel::{Analog, Pda, COUNTS_PER_AU};
pub use checksum::Checksum;
pub use event::{Event, Precursor};
pub use event::{EVENT_LEN, PREAMBLE_V64};
pub use head::{header, Device, HEADER_LEN};
pub use index::FlatPeaks;
pub use packet::{FtPacket, Orbitrap, Profile, ProfileChunk, Window, LAYOUT, WIDE_MZ};
pub use trap::StepProfile;
pub use writer::{Fields, IndexRow, Instrument, MsTail, MsWriter, RawWriter, NO_METHOD_EVENT};

/// An index offset past the end of every synthetic file: an entry that points nowhere.
pub const PAST_THE_END: u64 = 0x7fff_0000;
