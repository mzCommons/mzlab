# mzlab-bridge

What the small wasm-bindgen bridges of the site share: the version the page checks, the panic hook, the JSON text of an error and the readers of the bytes that JavaScript holds.
A plain library, linked into each `*-wasm` crate through the `bridge!` macro. It exports nothing by itself.
