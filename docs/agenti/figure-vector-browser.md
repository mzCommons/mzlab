# Frozen figure parity in Chromium and the CLI

Run `python3 tools/figure_vector_browser_probe.py --cli /path/to/mzlab-cli --figure /path/to/figure` from a full checkout. Use a release CLI and the web-target wasm-bindgen output for `mzlab-figure-wasm` from the same commit. The probe starts no builds. Install Pillow, ReportLab, Playwright Chromium and Poppler's `pdftotext` and `pdftoppm`. Set `MZLAB_CHROMIUM` for an alternative Chromium executable. Run `python3 -m pytest tests/test_figure_vector_probe.py` for the validator tests without these optional dependencies.

The [shared preview fixtures](figure-formats.md) provide two 720 × 360 plots, each with axes, a trace extending below zero and a scientific label. Chromium renders the reference PNG via the actual preview module. All browser routes are local. The two Rust encoders receive the same scene JSON in the CLI and the web binding. The CLI runs twice and must give deterministic bytes, matching JSON and exactly the bytes returned by WASM.

The probe compares the coordinates and path order of both axes and trace, reads the SVG label and extracts the PDF text with Poppler. It checks the PDF page at 300 dpi (172.8 × 86.4 points). Chromium rasterises SVG and Poppler rasterises PDF at the original resolution. Blue trace bounds may differ from the PNG by at most one pixel per edge. This tolerance is for antialiasing. Coordinates within these integer fixtures must match exactly. The raster copies are measurement aids only.

Require a zero exit code in addition to both JSON lines. The last checks reject malformed scenes in both formats and unsupported PDF text (Δ) without touching an existing CLI output or emitting a WASM chunk.

## Measured example

| Label | SVG bytes | PDF bytes | Trace bounds for both, px |
| --- | ---: | ---: | --- |
| m/z 184.0733 | 824 | 1054 | 40, 84, 660, 316 |
| RT 3.125 min | 792 | 1018 | 40, 69, 660, 309 |

This run used CLI SHA-256 `85367996d473cb3e70f2c56966298da0a170d87cfdf8292856cac0d0074dbbed` and WASM SHA-256 `98d2eb73428479e63359a1ddbdb429d1ac7a2a43bcd2f7706ac9b1e60265b1ce`. Their source revisions were unverified. Linear memory capacity stayed at 32 MiB. This does not establish process peak memory or startup cost.

The synthetic comparison does not test live chromatogram capture, Tauri or export of every panel. PDF uses reader-provided Helvetica with printable ASCII. Font embedding and Unicode coverage remain open. The probe adds no production dependency or export control.

## Renderer memory on Linux

Add `--renderer-peak` to the command above on Linux with access to Chromium's
`/proc` entries. Expect eight JSON lines and a zero exit status. Each scene
and format starts in a fresh browser at 1440 × 900 and again at 820 × 1180
with touch emulated. The exported plots remain 720 × 360 in both viewports.

Each format's `renderer_hwm_kib` pair records the largest individual renderer
`VmHWM` in KiB after PNG preview and after the first vector export. The latter
includes loading the binding, initialising WASM and transferring the result.
Rasterising the exported vector and testing invalid inputs happen later.
The probe checks that the preview requested neither the binding nor the
module, and that export requested each exactly once. `module_bytes` gives
the uncompressed WASM file size.

These are process lifetime high-water marks. Subtracting them cannot isolate
the encoder's allocation. Earlier activity can mask a later peak, and the
largest renderer can change between readings. Browser, GPU and other processes
are outside this metric. The isolated probe cannot establish total app memory,
real tablet limits or startup cost on the deployed site.

Example using the binary hashes above on Linux with Chromium 156.0.8078.79.
The WASM file was 1,124,682 bytes. Each cell shows preview → export in KiB
from one run, without a pass/fail threshold.

| Scene | Format | 1440 × 900 | 820 × 1180 touch |
| --- | --- | ---: | ---: |
| m/z 184.0733 | SVG | 66,784 → 93,428 | 65,264 → 71,700 |
| m/z 184.0733 | PDF | 65,808 → 75,892 | 65,708 → 71,936 |
| RT 3.125 min | SVG | 65,860 → 80,068 | 69,180 → 71,540 |
| RT 3.125 min | PDF | 67,684 → 72,912 | 68,092 → 80,044 |
