# Installing the library packages in the page

The steps are in `libraries.md` (slim packages, MZLT transport). This guide holds the browser checks and the measured cost.

- `e2e_library_transport.py`: cold install, cut and resume, stale and partial pieces, a wrong hash at each of the three levels, malformed metadata, unknown transport, no network, no file storage. The installed file and the search results are compared byte for byte with a complete build.
- `e2e_library_coverage.py`: choice by polarity or by package, an own library that stays, the limit of 16 active libraries.
- `lib_faults.py` is their server and makes the faults itself: WebKit shows no route the requests of a worker. A cut sends half a body, because a browser asks again by itself when it gets no byte.
- A download reads the catalogue again first, as the app does. After a new publication the pieces no longer match the list of a window that was already open.
- Safari and Playwright's WebKit drop a click when the text or the button under the pointer is replaced between press and release, even by the same words. The window draws its list two or three times while it opens: write only what changed.

## Cost in the browser (#6250, 23 Dec 2026)
Packages 2026.03+58e48cbe (ESI+) and +651b947d (ESI-), pieces from a local server, 4 cores, one run. `memory` is the rise of all the browser processes together. Every installed file has the `full` SHA-256. WebKit is the Linux build of Playwright, not Safari. Its `estimate()` still counts replaced files, and does not go down during the visit.

| package | transfer | Chromium: restored, ready | storage peak, memory | WebKit: restored, ready | storage peak, memory |
|---|---|---|---|---|---|
| `mzlab-pos` mzlt/1 | 14.5 MB | 2.4 s, 6.7 s | 149 MB, 302 MB | 1.9 s, 3.8 s | 317 MB, 493 MB |
| `mzlab-pos` slim | 23.4 MB | -, 4.4 s | 169 MB, 308 MB | -, 2.4 s | 292 MB, 518 MB |
| `mzlab-neg` mzlt/1 | 6.1 MB | 1.0 s, 2.5 s | 55 MB, 166 MB | 1.0 s, 1.8 s | 98 MB, 312 MB |
| `mzlab-neg` slim | 10.9 MB | -, 1.8 s | 60 MB, 152 MB | -, 1.2 s | 86 MB, 291 MB |

The compressed transfer saves 8.9 MB on ESI+ for about 2 s of work. Below about 35 Mbit/s it is also the faster one. Not measured: Safari on a Mac and on an iPad.
