# Spectrum under the chromatogram of a Flow compound

`flow/lazy/flow-button-scan.js` (`U.scan`): a click, a tap or the arrow keys on the chromatogram of a compound show the mass spectrum of that time under it, for the chosen file. Passing over the chromatogram says only the minutes.

- Scans come from the indexes Data reads (`api/nearest_scan`, `api/spectrum`); the drawing uses Data's `axes`, `drawSpec.sticks` and `profileLine`.
- A mark on a trace says where an MS2 of the row was taken (`api/dda`, precursor within 0.7 Da at unit resolution, 0.02 Da otherwise).
- A drag zooms the m/z axis; the keys move, widen or narrow it; a double click gives the whole range.
- The module knows nothing of the layout: the page places `section` and hands it the box of the chromatogram (`listen`). The chromatogram gives its places in `svg.at`.

Test: the last steps of `tests_e2e/e2e_flow_compound.py`.
