# Figure export evidence

The panel preview in `mzlab/web/figure-preview.js` copies the canvas pixels. Its PNG is the reference for appearance. A bitmap cannot recover the plotted geometry, text or scientific precision. An SVG image wrapper and a full-page PDF image would lose selectable labels and vector paths. This probe does not add export formats to the application.

## Offline check

Run `python3 tools/figure_formats_probe.py` from the repository root on Linux with the optional dependencies below. Use Playwright Chromium or set MZLAB_CHROMIUM to the browser executable. Browser requests are intercepted locally. The probe reads no sample files, writes no export files and requires no production dependencies.

The same synthetic spectrum and chromatogram drive a canvas through snapshotPanel and renderFigure, and two independent vector drawings. The scenes include a below-baseline signal and one scientific label each. Integer pixel coordinates refer to the top left. The PDF uses a flipped y axis. At 72 dpi the blue trace bounding boxes in Chromium SVG and Poppler PDF must match the PNG within one pixel on each edge. This checks extents, not every path vertex, typography or label collision.

| Scene | PNG trace bounds (exclusive right and bottom) | SVG bytes | PDF bytes | TIFF bytes | Deflate TIFF bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| m/z 184.0733 | 40, 84, 660, 316 | 414 | 40445 | 1037046 | 3991 |
| RT 3.125 min | 40, 69, 660, 309 | 398 | 40427 | 1037046 | 8873 |

Two Linux runs with Chromium 156 gave Python peak RSS of 47044 and 47136 KiB including imports and checks. This excludes browser and Poppler processes. Sizes depend on the fixture font and tool versions. Each encoder must reproduce its bytes twice for the same input in one process. PNG creation metadata is excluded from that comparison.

## Offline SVG font fallback

On the built site, run `python3 tests_e2e/e2e_figure_scene.py`. The test opens the saved MS1 SVG in a fresh offline context at desktop and emulated tablet widths. After checking the original bytes it replaces only the preferred family in the reader with a missing name. The exported generic fallback must produce the same text advances as `sans-serif` alone, with nonempty bounds for visible labels and no additional requests.

The comparison preserves the exact decimal labels, a caption containing `MS² Δ μ µ H₂O`, text anchors and polyline coordinates. It checks layout and text retention. Nonempty bounds cannot rule out a missing-glyph symbol, and metrics can vary between readers. The SVG references local families and embeds no font files.

## Format decisions

- SVG needs a frozen scene with paths and labels from the same rendered frame. The probe emits two polylines and a text element. Only text content accepts supplied strings. XML escaping keeps a script and an external image payload inert. No external resources, event attributes or raster layers are emitted. The font is referenced by family, so glyph metrics can vary offline.
- PDF needs that same scene and an explicit page scale. The fixture is 720 by 360 points (10 by 5 inches), embeds a TrueType subset and keeps the label searchable with pdftotext. ReportLab invariant mode fixes metadata for the fixture. The output contains no image objects. Production parity requires deterministic object order, font subsetting and Unicode mappings.
- TIFF can consume the final raster directly. The independent Pillow read verifies all four channels byte for byte, unassociated alpha, 720 by 360 pixels, 300 dpi on both axes and uncompressed storage. The DPI tag changes physical size, not resolution. The probe rejects empty and oversized dimensions before requesting pixel bytes. The preview cap of 16777216 pixels allows 64 MiB per RGBA buffer. Each strip holds at most 64 rows and 256 KiB. At most 4096 strips are allowed. The probe retains the result in memory. A production writer needs a total allocation budget and streaming output.

## Dependencies and release boundary

The tools are local comparisons only. ReportLab 4.4.9 uses a BSD license, Pillow 13.0.0 uses MIT-CMU, Playwright 1.62.0 uses Apache-2.0. Python uses zlib (zlib license) for Deflate. Poppler tools (GPL) run as separate commands. Chromium has its own third-party notices. The fixture reads system DejaVu Sans under the Bitstream Vera terms with public-domain DejaVu changes. No fonts or generated documents are redistributed. Review the exact font license, embedding rights and notices before shipping any font.

A release needs a common Rust implementation for CLI, desktop and lazy web WASM, matching JSON errors and byte fixtures, a startup budget check and peak memory measurements on target devices. The probe does not demonstrate those properties. Keep identifiers opt-in and verify cancellation, repeated saves, dark backgrounds, dense labels and lossless replay of the captured scene before exposing a format.

## Embedded fonts and searchable PDF labels (#4900)

Keep PDF opt-in. Neither bundled family covers the complete test alphabet. Both lack the subscript and superscript signs `₊₋⁺⁻`. Atkinson also lacks subscript digits, superscript 0 and 4 through 9, the arrow, several Greek letters and U+00B5 (micro sign). It covers U+03BC (Greek small mu). Preserve the original code points. Never silently remove a charge, substitute a similar glyph or change an identifier.

Run `python3 tools/figure_pdf_font_probe.py` with optional fontTools 4.61.1 (MIT), Brotli decoding, PyMuPDF 1.26.6 (AGPL or commercial) and Poppler's pdftotext (GPL). The measurement used Node's local Brotli decoder via a test adapter. Installing fontTools with its woff extra supplies a Python decoder. These are offline developer tools only. No fonts, PDFs or new dependencies enter the shipped application.

The probe reads the shipped WOFF2 character maps, decodes each font to SFNT, subsets the supported fixture, embeds it in a one-line PDF and requires a ToUnicode reference. Poppler must recover the exact string, including punctuation. All four recovered `m/z 123.4567 · MS² – MS³ −1 ±2 ×3 Δ μ é`. Both OpenDyslexic faces additionally recovered `H₂O → CO₂ αβγ λ µ`. The sizes below are bytes for those different fixtures. Compressed PDF size includes the document wrapper and font, without plot geometry.

| Face | WOFF2 | SFNT | Subset | PDF |
| --- | ---: | ---: | ---: | ---: |
| Atkinson Hyperlegible Next Regular | 24896 | 64656 | 10004 | 7674 |
| Atkinson Hyperlegible Next Bold | 25928 | 66400 | 10140 | 7737 |
| OpenDyslexic Regular | 103336 | 176260 | 6176 | 6920 |
| OpenDyslexic Bold | 108068 | 184860 | 6180 | 6957 |

Both families declare SIL OFL 1.1 in their metadata and the accompanying `mzlab/web/fonts/OFL-*.txt` files. The OS/2 fsType values are 0 (installable) and 8 (editable), respectively. Neither sets the no-subsetting flag. OFL permits embedding. Retain copyright and licence notices with redistributed fonts, respect the OpenDyslexic Reserved Font Name for modified fonts and review the exact subset naming and distribution before release.

The production Rust encoder still uses base Helvetica. This experiment verifies extraction on supported strings only. A release requires a reviewed fallback or complete font, deterministic subsetting and Unicode mapping in Rust, measured memory, label bounds and matching desktop, CLI and WASM output.

## PowerPoint slide

`crates/mzlab-core/src/figure_pptx.rs` writes the frozen scene as one 16:9 slide: a group "Plot" with a freeform for each line and a text box for each label, no picture. Consecutive two-point lines with the same pen are one freeform, so a spectrum of thousands of sticks stays quick to open. The plot keeps its proportions and fills the slide inside a margin of half an inch. The font is the one of the theme (Arial), so the user changes all the labels at once.

The package is stored, not deflated: the same bytes on the site, in the app and in the CLI. It holds the smallest set of parts that PowerPoint accepts (theme, master, blank layout, slide) and the citation of mzLab in its properties. `Open-XML-SDK` (`OpenXmlValidator`, MIT) finds no error for Office 2010 and Microsoft 365. python-pptx and LibreOffice open it. It is in the menu of the figure dialog wherever SVG is.

## TIFF in the figure dialog (#4901)

`?figuretiff=1` adds TIFF to the format menu of the figure dialog, beside PNG and SVG. It is off by default until peak memory is measured on a physical tablet. SVG and PDF stay vector-only and TIFF is raster-only, so a vector-only dialog never offers it.

The TIFF takes the pixels of the PNG in the preview, read back from the same canvas as straight RGBA8. Caption and legend are the same.

When every pixel is opaque (solid background) the writer leaves the alpha channel out and the file is plain RGB, three bytes a pixel: [PLOS](https://journals.plos.org/plosmedicine/s/figures) and [PubMed Central](https://pmc.ncbi.nlm.nih.gov/pub/filespec-images/) refuse a TIFF with alpha. A transparent figure keeps straight alpha.

The strips are LZW (tag 259 = 5, no predictor), the compression PLOS asks for. LZW loses nothing. A raster that LZW would make larger, such as noise, stays uncompressed (tag 259 = 1), so no TIFF exceeds the size of its pixels plus the directory. The encoder is `figure_tiff/lzw.rs`. The strip lengths come before the strips in the file, so the pixels are compressed twice, once to measure and once to write: no second raster in memory.

TIFF starts at **300 dpi**, the minimum both ask for. The entry is in the Scale menu only while the format is TIFF. The printed size stays that of the panel on screen, at 96 CSS px an inch, so the scale is `300 / (96 × screen ratio)`. A plot that can leave as SVG is drawn again at that scale from the same frozen scene (`paintScene` in `figure-scene.js`), with sharp lines and text and the SVG layout: intensity title above the plot, no label halos.

Any other plot gets its screen pixels enlarged, and the status line says so. A figure over 16.7 Mpixel is refused with the usual message: 1× and 2× remain, with a tag of `96 × screen ratio × scale` dpi. The preview image stays the PNG. Save writes `figure.tiff` and the status line gives size and dpi.

The website sends the raster to its own short-lived worker, which calls the shared `figure_tiff` of the lazy `figure` module (`mzlab-figure-wasm`) and ends after each encode, so the WASM memory returns to the browser. The desktop app posts the same bytes to `figure/tiff?width&height&dpi`. Both refuse anything but a TIFF reply. In the app the TIFF entry stays only if a 1 × 1 probe passes, like SVG and PDF.

`tests_e2e/e2e_figure_tiff.py` saves four TIFFs from a live spectrum (1×, 2× and 300 dpi, solid and transparent), parses and decompresses them without a TIFF library, compares every pixel with the PNG preview, checks the dpi tag and that the live analysis does not change. It also checks the printed width at 300 dpi, the sharp edges of a redrawn line and that the menu has no TIFF without the flag. Byte parity of the writer between CLI, WASM and desktop stays in `tests/test_figure_tiff_wasm.py` and `crates/mzlab-desktop/tests/parity_figure_tiff.rs`.

Still open before the flag goes away: peak memory on a physical tablet ([browser probe](figure-tiff-browser.md)) and a decision on whether to cap TIFF below the 16.7 Mpixel preview limit on small devices.
