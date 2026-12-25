# mzlab-attributio-wasm

wasm-bindgen bridge of the Attributio table of levels (`mzlab-feat`, feature `attributio`).
A `.wasm` of its own, loaded by mzFinder in administrator mode when a campaign folder is chosen.
The page hands it the campaign files by `read(k, offset, length)`; errors are JSON `{error_key, params}`.
With the feature `all` it also imports an official regulatory list (ECHA Candidate List, Proposition 65) for the Library window (`docs/agenti/normative.md`).
Area file: `docs/agenti/attributio.md`.
