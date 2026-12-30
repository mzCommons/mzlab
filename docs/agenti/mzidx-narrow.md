# MS2 arrays stored in 32 bits (`.mzidx` version 7)
In a section of level 2 or above, `mz` or `inten` is written as `<f4` when every one of its values is exactly a 32-bit number.
- **Rule**: the test is bit for bit and each array is judged on its own (`mzidx/first.rs`, `see_width`). One value that is not exact keeps the whole array in 64 bits. MS1 is not touched.
- **File**: the section lists the arrays in `narrow`; its `dtype` stays `<f8`, the type every reader gets. A section that shares its peaks has the `narrow` of its table.
- **Version**: 7 when something is narrowed; otherwise the bytes are those of version 5 or 6. Older indexes are read as before and the site keeps them.
- **Reading** (`idxshared/narrow.rs`): such an array has a place past the end of the file (from 2^50) and `Index::bytes` widens it, with one read into the second half of the buffer. No route knows of it.
- **Proof**: `tests/mzidx_narrow.rs`; `tests/mzidx_parity.rs` (`wide`): the bytes are those that `compact` of `tools/mzidx_reference.py` makes from the index of the Python builder. The Python reader does not read version 7.
