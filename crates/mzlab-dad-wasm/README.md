# mzlab-dad-wasm

wasm-bindgen bridge of the diode-array analysis of `mzlab-core`: peak purity, blank subtraction and the UV-Vis slot of a feature.
A `.wasm` of its own, loaded by the worker of the engine on the first UV analysis. The engine keeps the optical matrix and hands it over as bytes.
The app and the CLI run the same functions natively.
