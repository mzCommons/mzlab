# Third-party crates kept here

Three crates copied from their authors and changed for mzLab. Each folder has the license of the original and a list of the changes. They are outside the workspace (`exclude` in the root `Cargo.toml`), and their entry in `docs/licenses/THIRD-PARTY-LICENSES.md` says which version was copied.

- `opentfraw/`: reads Thermo `.raw` files. Used by `mzlab-core` and `mzlab-lettori`.
- `ruzstd/`: decodes Zstandard. Used by `mzlab-lettori`, `mzlab-parquet` and `mzlab-lib`, through `[patch.crates-io]`.
- `sci-form-embed/`: makes a 3D geometry from a structure, with the same numbers on every system. Used by `mzlab-chem`.
