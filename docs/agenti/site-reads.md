# Reads of the workers of the site

In a browser worker each read of a file (`FileReaderSync` over a Blob, a synchronous OPFS handle) is a round trip to the browser process. In Chromium one costs about 0.2-0.4 ms, whatever its size up to some hundred kB. A route that asks for thousands of short pieces waits for the reads, not for the engine.

## Bench
`python3 tools/bench_site_reads.py [--site DIR] [--only WORD,...] [--runs N] [--browser chromium|firefox|webkit] [--json]` (needs a built site and Playwright). It counts reads, bytes and time of 40 routes of `rust-worker.js` and of the mzFinder steps on synthetic files, without changing the product. The column `sha` compares the answers of two sites. The mzFinder rows need the module `hr` in `wasm-feat/`.

## Rules
- `rust-read-ahead.js`: `readAhead` for a request that walks the spectra of an mzML; `readIndex` for every `.mzidx`. `readerFor(blob, held)` uses `readIndex` by itself when `held` is given.
- `readIndex` follows six runs at once, because the columns of an index (m/z, intensity, scan) are read in turn. A window starts at 32 KiB and doubles up to 256 KiB. Two reads more than 64 KiB apart are no run: a wider limit read twice the bytes when a file opens.
- The windows go at the end of each request (`closeWindows`). An index that stays open keeps no window, and a file that changes is read again.
- `openHeld` of `feat-worker.js` holds one whole index during detection and preview, which go over it up to seven times. `holdOf` sets the limit: a quarter of the budget of the page for all the detections at once, never over 64 MB each. With 4 GB (budget 512) and 4 workers that is 32 MB each.

## Measured
Chromium headless, 4 vCPU cloud machine, index of 25 MB, median of 5 requests, two rounds alternated. Same SHA-256 for every answer in the three browsers.

| route | before | after | reads |
|---|---|---|---|
| `subxic` | 1846 ms | 73 ms | 6940 → 55 |
| `mdf` | 295 ms | 69 ms | 967 → 60 |
| `rawms2?op=where` | 172 ms | 130 ms | 387 → 105 |
| `rawxic` | 244 ms | 191 ms | 390 → 108 |

- Opening the file: 1376 → 722 reads, 44 → 50 MB, time inside the reads not longer. The other routes did not change.
- Firefox: `subxic` 360 → 41 ms, `mdf` 71 → 27 ms, the others within the noise. Playwright's WebKit on Linux, which is not the real Safari: its OPFS reads cost microseconds, so nothing changes beyond the noise.
- Peak memory of detection, 4 workers with an index of 61 MB each: about 600 MB when nothing is held, 865 MB with the index held (page process), 4.5 → 2.2 s. With the limit of a machine with 4 GB (budget 512) the peak is about 640 MB instead of 880, and the detection takes 3.2 s instead of 1.7. A budget of 1024 changes nothing, nor does an index under 32 MB.

## Not worth a window
- An index over the limit of `openHeld`: `readIndex` in front of it saved no time, because detection already reads large blocks.
- `dda_window` over a whole run, `spectrum` over a window, `tic_background`, `map`: they already read in blocks of 256 KiB, and the time goes with the bytes.
- Not measured: `masscal`, `pfas`, the readers of maker's files, the Flow steps.
