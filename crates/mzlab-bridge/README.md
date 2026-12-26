# mzlab-bridge

What the small wasm-bindgen bridges of the site share: the version that the page checks, the panic hook, the text of an error and the readers of the bytes that JavaScript holds.
A plain library, linked into the `.wasm` of each bridge (the `*-wasm` crates): it makes no `.wasm` of its own.
Area file: `docs/agenti/wasm-caps.md`.
