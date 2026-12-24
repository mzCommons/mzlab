# Speed measurements of the `.wiff` reader

One row per speed change, in the order they were made; same columns and rules as `measurements-speed.md`. The older rows are in `measurements-speed-raw.md`.

| Step | Before | After | % |
|---|---|---|---|
| `probe` of the `sciex` module from the block heads (WIFF-PROBE-LIGHT), headless Chromium, `File` reads, N=10 interleaved, median; synthetic 32 MB survey run (on real TOF and QTRAP pairs, known from their method, about −90 % and at most 1 MB of the `.wiff.scan` read) | 225 ms | 93 ms | −59 % |
| Four real `.wiff` pairs of the private library (one low-resolution, 3 TOF; 4-91 MB `.wiff.scan`): the open pass counts the points of a block without storing them, and the nibble stream of a low-resolution scan is read eight bytes at a time (`wiff/points.rs`); `readers::open` + index, then every scan (`--features estesi`, files in memory, 4 vCPU, best of 10, two alternating rounds; the machine was noisy); index and mzML identical on eight pairs (SHA-256) | open: low-resolution 40 ms, TOF 155-416 ms | 21 ms; 140-332 ms (every TOF scan: unchanged) | −48; −3 to −20 |
| OLE2 container (`ole.rs`): the consecutive sectors of a stream are read with one read, not one read per sector; reads during `file info` (strace) on three real `.wiff` of 45-85 MB, and time of `file info` and `file index` (release build, files on disk, best of 9). Two of the three times move by 2-5 %, within the noise of the machine; `.mzidx` and mzML identical on 41 real pairs (SHA-256) | 5,104, 14,034 and 6,742 reads; info 224-1,031 ms, index 195-897 ms | 728, 643 and 1,450 reads; info 195-920 ms, index 186-788 ms | reads −79 to −95 %; time −2 to −13 % |
