# Browser TIFF parity probe

Run `python3 tools/figure_tiff_browser_probe.py` from a complete Linux checkout. Use a release `mzlab-cli` and web-target wasm-bindgen output for `mzlab-figure-wasm` from the same revision. Supply `--cli /path/to/mzlab-cli --figure /path/to/figure` to override `target/release/mzlab-cli` and `site/static/wasm-feat/figure`. No build is started. The shared [preview fixture](figure-formats.md) imports Pillow, Playwright and ReportLab. Use Playwright Chromium or set `MZLAB_CHROMIUM`. The process needs local access to Linux renderer status in `/proc`.

## Offline tablet run

1. On the host, run `python3 tools/figure_tiff_browser_probe.py --tablet-html tablet.html` with a fresh output path. Record the printed HTML SHA-256 and build revision. The page embeds the binding and WASM from `--figure` and shows both hashes. Transfer just this file to the device.
2. Open it in a browser that supports local scripts, WebAssembly and downloads. If the tablet only opens a document viewer, serve the file from a local static server. After the page says **Ready**, disconnect the network. With other tabs closed, start the platform memory profiler, tap **Run once**, then **Save TIFF**. Record the model, OS, browser version, WASM capacities, chunk count, peak process memory and any tab reload or failure.
3. Copy the unmodified download back and run `python3 tools/figure_tiff_browser_probe.py --verify-tablet preview.tiff` with the matching CLI. Require a successful exit. The host compares the file hash with fresh native output before checking every pixel and TIFF tag covered by the maximum-size test.

The page exercises the 4096 × 4096 writer without user data. The binding and module embedded in the page also occupy memory. The reported WASM capacities alone cannot establish peak process memory. An offline Chromium touch emulation passed the download and host checks. Physical tablet measurements remain outstanding.

## Preview fixtures

The default run produces four JSON lines. Fresh Chromium instances at 1440 × 900 and 820 × 1180 (touch emulation) render the same synthetic spectrum and chromatogram, each with a negative signal and a label. Requests are intercepted locally. Only the probe's encode step requests the web binding and WASM. The browser control, worker and application startup path are outside this harness.

Pillow decodes the 720 × 360 transparent PNG preview to straight RGBA8. Both transports receive those exact bytes. The probe requires byte-identical TIFF, CLI JSON agreement, LZW strips with a partial last strip, straight alpha, 300 dpi on both axes and identical decoded pixels. Empty inputs at 4096 × 4096 and 4096 × 4097 distinguish a wrong buffer length from a dimension refusal without allocating a 64 MiB fixture. Neither may emit a chunk.

`module_bytes` counts uncompressed WASM on disk. `wasm_memory_bytes` reports linear memory capacity before validation and after encoding, plus the chunk count. `renderer_hwm_kib` records the largest individual Chromium renderer RSS high-water mark after preview and after download. It includes the test transport, base64 input, browser and blob costs. It excludes the CLI, Python and other Chromium processes. These readings describe the small preview fixtures only.

## Application startup and PNG

Run `python3 tests_e2e/e2e_rotte_lazy.py` against the built site. A fresh browser context records requests before navigation. The test expects no `wasm-feat/rotte/` or `wasm-feat/figure/` requests through startup, PNG preview and decoding the saved PNG. It then blocks the first molecule lookup, checks that the next call fetches the shared WASM once and verifies reuse across routes.

The test blocks service workers to isolate application requests. With offline caching enabled, `sw.js` can download both the binding and WASM in the background even before a figure opens. This check establishes lazy loading by the app only. It does not measure total network traffic or a TIFF control.

## Maximum pixel count

Add `--max-size` to run only the 4096 × 4096 stress case. Allow at least 200 MiB of temporary storage plus space for Chromium. The CLI receives a 64 MiB fixture written row by row. Its input and output are deleted before launching Chromium. Each fresh renderer generates the same straight RGBA8 pixels locally without a base64 transfer. RGB encodes the pixel coordinates, including under fully transparent pixels. Alpha varies across each row. This exercises the writer at the pixel cap independently of the canvas preview and its labels.

The two JSON lines record the CLI and WASM binary hashes and the verified TIFF SHA-256. The probe requires matching output digests, the expected CLI JSON, 256 LZW strips, 300 dpi, straight alpha and every pixel decoded by Pillow. The baseline is taken before generating the browser raster. The second renderer high-water mark includes the raster, encoder, blob and download. Linear memory capacity is a separate measurement and must not be added to renderer RSS.

Before LZW, one Linux Chromium run produced 67,111,110 bytes in 1,025 chunks at both sizes. WASM capacity rose from 33,554,432 to 100,728,832 bytes. Renderer high-water marks in KiB were 63,780 → 333,916 at 1440 × 900 and 65,032 → 334,440 at 820 × 1180 with touch emulation.

| Artifact | SHA-256 |
| --- | --- |
| CLI | `85367996d473cb3e70f2c56966298da0a170d87cfdf8292856cac0d0074dbbed` |
| WASM | `98d2eb73428479e63359a1ddbdb429d1ac7a2a43bcd2f7706ac9b1e60265b1ce` |
| TIFF | `401c13a4b1c4b201e61a50b19ee452f5e468c1a68a281ca3be371cbea69a3c0e` |

## Repeat from one main revision

The earlier binaries had unverified source revisions. For the repeat, both GitHub Actions runs built main commit `2b0082f12f7897cdbb381bafe0a82648a7e984fc`. Check the run head and compare each downloaded ZIP with its GitHub SHA-256 digest before extracting it.

| Input | Run | Artifact | SHA-256 of extracted file |
| --- | --- | --- | --- |
| mzlab-cli | 49861072925 | 17029428251 | `d27774012a0a789751ac3857775eb4491c29525638607f7a07999a909646e4c0` |
| mzlab_rotte_wasm_bg.wasm | 49861073065 | 17028283154 | `a8180a575631df8e575546c988c9ff3cb6c398d6d014be92fc13d06889135838` |
| mzlab_rotte_wasm.js | 49861073065 | 17028283154 | `f474e7d7f57372db439cefb15baa0ad29674f57ab0ef91e946b83a4a28540665` |

Use the probe and preview scripts from the same commit. Pass the extracted CLI to `--cli` and the directory containing the binding and module to `--figure` (`--rotte` at that commit, when the encoder was in `rotte`). Run once with the preview fixtures and again with `--max-size`.

Both spectrum and chromatogram previews passed at both viewport sizes. The two 4096 × 4096 exports matched the TIFF digest above, including the independent pixel and tag checks. Chromium renderer high-water marks in KiB went from 66,620 to 333,804 at 1440 × 900 and from 64,872 to 334,000 at 820 × 1180. WASM capacity grew from 33,554,432 to 100,728,832 bytes in each run.

The standalone HTML also passed in offline Chromium with emulated touch at 820 × 1180. The host verified the saved download against the same CLI. With LZW (branch `claude/figure-tiff-lzw`, same fixture, 51,906,092 bytes in 793 chunks) WASM capacity still grows from 33,554,432 to 100,728,832 bytes. The high-water marks were 107,676 → 365,516 KiB at 1440 × 900 and 109,708 → 367,276 at 820 × 1180. The growth is about 252 MiB against 263 before LZW. The baselines come from different machines and do not compare.

The SHA-256 of this TIFF is `be564e429511be99078d58d3fd7d21830bef3c00258c4770ed84fa0fc80d0760`. The digests above belong to the uncompressed writer.

Measure peak memory on a physical tablet before enabling a TIFF control. Renderer high-water marks and WASM capacity do not establish a safe tablet budget.
