//! The same test as the engine's (`mzlab-core/tests/wiff_periods.rs`, included as is) against the reader of the `sciex` readers module: a method of
//! several periods is read, and refused, in the same way in both builds.
#![cfg(feature = "sciex")]

#[path = "../../mzlab-core/tests/wiff_periods.rs"]
mod same;
