# Files of sci-form 3.3.0 changed for mzLab

Source: [sci-form](https://github.com/jigonzalez930209/sci-form) 3.3.0 (sci-form contributors, MIT, `LICENSE`), crates `sci-form-core`, `sci-form-ff` and `sci-form-conformer`.

**Why.** The embedding of a molecule in 3D is chaotic: when the last bit of one sine is different, the final coordinates move by 1e-4 to 1e-2 Å, or another conformer comes out. The original calls the maths library of the system, and those of macOS, Windows and Linux differ in the last bit. So the same drawing had one shape in the site and another one in the app.

**What changed.**
- `sin`, `cos`, `acos`, `atan2`, `ln` and `cbrt` go through `src/fm.rs`: the `libm` crate in a native build, std in the `.wasm`, where std is the same code.
- `bounds/geometry.rs`: `BondOrder` is `non_exhaustive` outside its crate, so `Single | Unknown` became `_`.
- Left out: the `f32` versions, the functions that mzLab does not call and the test-only log lines. `stereo.rs` holds the five items of `sci-form-core` that are private there.

| File | From |
|---|---|
| `src/bounds/geometry.rs`, `src/bounds/matrix.rs` | `sci-form-core` `distgeom/bounds/` |
| `src/stereo.rs` | `sci-form-core` `stereo.rs` |
| `src/etkdg/energy.rs`, `gradient.rs`, `optimizer.rs` | `sci-form-ff` `forcefield/etkdg_3d/` |
| `src/conformer.rs` | `sci-form-conformer` `conformer.rs` |

**A new sci-form version**: copy the same functions again, change the maths calls, and compare with `cargo test -p mzlab-chem --test view`.
