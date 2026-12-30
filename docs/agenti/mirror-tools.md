# Mirror tools of the «Libraries» tab (`ident-specchio.js`, LIB-MIRROR-TOOLS)

Under the mirror (`ident-specchio.js`, LIB-MIRROR-TOOLS):
- «Loss labels» writes the loss from the precursor on each matched peak: one decimal in unit resolution; in high resolution four decimals and, when the engine finds one within 3 mDa, the simplest formula from `api/composition` (the call «Identification» makes). The mirror leaves 36 px more headroom while it is on.
- «Enlarge» opens the spectrum in the «Identification» window (`LIB.whatIs`).
- «PNG» and «SVG» save the mirror on white with the library, precursor, entropy, cosine, matched peaks and Δ precursor written on it (`saveBlob`: same bytes in the site and the app). «Copy row» copies the chosen candidate as one tab-separated row with the provenance line.
- `LIB.mirror` records `lo`, `hi`, `W`, `H` next to `X`, `mid`, `half` in `cv._mg`, so the figure uses the same geometry. Not done: the fragment sub-formula from the library formula (only the formula of the loss).
- A result carries the key of the spectrum it was searched for (`S.res.key`). While a new scan waits for its search, the old result stays on screen, but the loss labels, PNG, SVG and «Copy row» are off for it, so a figure never mixes the precursor of one spectrum with the scores of another.
- «Copy row» asks the shared formatter (`PROV.tsv`) for the provenance line; when the engine cannot give it, the row is copied bare and the toast says so. A failed formula request is retried the next time the switch is turned on.
- Test: `e2e_ident_librerie` (step «mirror tools»). The «Enlarge» test stubs `LIB.whatIs`; the window has its own tests.
