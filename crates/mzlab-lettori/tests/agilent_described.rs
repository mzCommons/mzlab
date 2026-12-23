//! The same tests as `mzlab-core/tests/agilent_described.rs` (included as is) with the features of the `agilent` readers module: the
//! site describes a scan as the app and the CLI do.
#![cfg(feature = "agilent")]

#[path = "../../mzlab-core/tests/agilent_described.rs"]
mod same;
