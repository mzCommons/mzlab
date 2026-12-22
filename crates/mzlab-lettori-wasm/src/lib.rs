//! The `.wasm` modules of the page that read files outside the engine, one per feature: the readers of the makers' formats (`lettura`, one module per family) and `valida`, the mzML
//! validator of `mzlab-cli file validate` (its own module, loaded only when the user validates a file: the PSI-MS table keeps it out of `aperti`).
#[cfg(feature = "lettura")]
mod reading;
#[cfg(feature = "lettura")]
pub use reading::*;
#[cfg(all(feature = "lettura", feature = "thermo"))]
mod early_tic;
// `sciex-cold` only writes the mzML of a sample: the listing of a pair and the views of its detector are in `sciex`
#[cfg(all(feature = "sciex", not(feature = "sciex-cold")))]
mod open_part;
#[cfg(all(feature = "sciex", not(feature = "sciex-cold")))]
pub use open_part::{native_samples, open_part, sample_ranges};
#[cfg(all(feature = "sciex", not(feature = "sciex-cold")))]
mod wiff_method;
#[cfg(all(feature = "sciex", not(feature = "sciex-cold")))]
pub use wiff_method::wiff_needs2;
#[cfg(any(feature = "wiffwrite", feature = "sciexmetodo"))]
mod jsmember;
#[cfg(feature = "sciexmetodo")]
mod sciexmetodo;
#[cfg(feature = "valida")]
mod validate;
#[cfg(feature = "wiffwrite")]
mod wiffwrite;
#[cfg(all(
    any(feature = "aperti", feature = "mzpeak", feature = "hdf5"),
    not(feature = "zstd")
))]
mod zstd_call;
#[cfg(all(feature = "zstd", not(feature = "lettura")))]
mod zstd_decoder;
