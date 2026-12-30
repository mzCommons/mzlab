# Installing the library packages in the page

The steps are in `libraries.md` (slim packages, MZLT transport). This guide holds the browser checks and the measured cost.

- `e2e_library_transport.py`: cold install, cut and resume, stale and partial pieces, a wrong hash at each of the three levels, malformed metadata, unknown transport, no network, no file storage. The installed file and the search results are compared byte for byte with a complete build.
- `e2e_library_coverage.py`: choice by polarity or by package, an own library that stays, the limit of 16 active libraries.
- `lib_faults.py` is their server and makes the faults itself: WebKit shows no route the requests of a worker. A cut sends half a body, because a browser asks again by itself when it gets no byte.
- A download reads the catalogue again first, as the app does. After a new publication the pieces no longer match the list of a window that was already open.
- Safari and Playwright's WebKit drop a click when the text or the button under the pointer is replaced between press and release, even by the same words. The window draws its list two or three times while it opens: write only what changed.

## Download, step by step (#7769, 23 Dec 2026)
- The assistant and the window share `turn` of `libreria-prendi.js`: one download at a time (`llm-libraries.md`).
- `libreria-rete.js` (page) and `download/pieces.rs` (app) bring the pieces. They count the bytes as they arrive. A line that drops, or gives nothing for 20 s,
  is asked again after 0.5, 1.5, 4 and 8 s with `Range`, from the byte it reached. A try that brought new bytes starts the waits again. 5xx and 429 count as a lost line.
- One piece at a time below 2 MB/s, then four together. On the published site the four pieces of ESI+ took 1.0 s one by one and 0.3 s together.
- Progress: `{piece, pieces, bytes, total}` with `waiting` while the line is down, then `phase` `unpack` and `index` with `frac` (0 to 1 over both).
  `frac` comes from the bytes written, so it moves with the work. The bar gives the download 80 % of a package and the two phases 20 %.
- The page asks the browser for the SHA-256 of files up to 96 MiB. The JavaScript one took 1.4 s of an ESI+ install, the browser takes about 0.15 s.
- `write_index` sorts each bucket by radix (`sort_entries`), with the same bytes: `complete_index` of ESI+ went from 2.4 s to 1.0 s in Node.
- The largest step left is `restore_transport`: ruzstd compresses again at `opt-level` z. At 3 it takes half the time and adds 32 KB, over the cap of `librerie`.
- ESI+ in Chromium, local server, before and after: 200 Mbit/s 8.1 s and 5.2 s, 10 Mbit/s 18 s and 16.5 s, 2 Mbit/s 66 s and 64 s. On a slow line the line is what is left.

## What a package says before the download
- `energies` of a catalogue entry (`one`, `several`, `unstated`) counts its spectra by the collision energy their source states: one value, a list, range or ramp (merged or stepped spectra), or nothing. `mzlab_lib::energy` reads the text, the `build` example counts the finished package (`--report`), `librerie_pacchetti.py` copies it. The GC-EI package has none. `replicates` is `merged` (`repeats_left_out` says how many) or `kept`.
- The window shows them under each package of «Choose experimental MS² packages» and in the tooltip of the lists, before and after the install (`contentText`, `libreria-tip.js`). `lib default` gives `energies` and `replicates` of the packages it picks. A catalogue without the two fields shows nothing.
- One match: its energy is the `ce` of `libmatch/1`, shown under «Details» as `CE`, with the accession of the source record. The merged MSnLib spectra list all their energies there.
- The choice offers measured MS2 only. GC-EI is a package of the list below it, predicted spectra are links, and pseudo-MS2 is not built into any package.

## Cost in the browser (#6250, 23 Dec 2026)
Packages 2026.03+58e48cbe (ESI+) and +651b947d (ESI-), pieces from a local server, 4 cores, one run. `memory` is the rise of all the browser processes together. Every installed file has the `full` SHA-256. WebKit is the Linux build of Playwright, not Safari. Its `estimate()` still counts replaced files, and does not go down during the visit.

| package | transfer | Chromium: restored, ready | storage peak, memory | WebKit: restored, ready | storage peak, memory |
|---|---|---|---|---|---|
| `mzlab-pos` mzlt/1 | 14.5 MB | 2.4 s, 6.7 s | 149 MB, 302 MB | 1.9 s, 3.8 s | 317 MB, 493 MB |
| `mzlab-pos` slim | 23.4 MB | -, 4.4 s | 169 MB, 308 MB | -, 2.4 s | 292 MB, 518 MB |
| `mzlab-neg` mzlt/1 | 6.1 MB | 1.0 s, 2.5 s | 55 MB, 166 MB | 1.0 s, 1.8 s | 98 MB, 312 MB |
| `mzlab-neg` slim | 10.9 MB | -, 1.8 s | 60 MB, 152 MB | -, 1.2 s | 86 MB, 291 MB |

The compressed transfer saves 8.9 MB on ESI+ for about 2 s of work. Below about 35 Mbit/s it is also the faster one. Not measured: Safari on a Mac and on an iPad.
