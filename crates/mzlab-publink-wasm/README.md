# mzlab-publink-wasm

wasm-bindgen bridge of `file fetch` (`mzlab_core::publink`, docs/agenti/public-link.md): the archive a link names, the addresses to ask, the `public-files/1` document and the
size and MD5 check of each file. It makes no request: `mzlab/web/public-link-worker.js` does. A `.wasm` of its own, fetched when a person gives a link.
