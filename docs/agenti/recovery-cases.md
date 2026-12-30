# Recovery cases: broken files, stale indexes, stopped calls

`tools/recovery_cases.py` damages a synthetic Thermo `.raw` in 22 ways and says what the CLI does with each. It is the shared bench for the open recovery items of RAW-OPEN (#4770), WASM-PERF-AUDIT (#5457) and DESIGN-RECORD-PERFORMANCE (#5743): a clear, recoverable error and no poisoned cache. Native CLI only. Nothing here covers the site (OPFS quota, a cancel in a worker, a tablet); those cases need a browser and stay in the issues.

## Run it

```
cargo build --release -p mzlab-cli
cargo build --release -p mzlab-lettori --features thermo --example thermo_synthetic
python3 tools/recovery_cases.py run [--scans 3000] [--only C] [--json]
python3 tools/recovery_cases.py table
```

`run` writes two whole files with `thermo_synthetic` (invented numbers, two seeds). It reads the first one three ways, `file info`, `file items` and `file convert`, and keeps the answers as the reference. Per case it then:

1. applies the damage to a copy (a cut, junk bytes, another content under the same name, a damaged index entry, a call stopped with SIGKILL, a cache path that is a file);
2. reads the copy with no cache, with `--cache`, and with `--cache` again. The cached answer must equal the bare one, and the second read the first (otherwise `poisoned`);
3. puts the whole file back under the same name, size and time, and reads it with the same cache. The answer must equal the reference (otherwise `poisoned`).

Outcomes per read: `same`, `partial` (exit 3 with a `warn.*` key), `refused` (non-zero exit with an `err.*` key). The failing ones: `crash` (a signal or exit 7), `poisoned`, `unnamed` (a non-zero exit with no key) and `silent` (exit 0, other data). Exit 1 when a case fails. The only silent reads allowed are the ones in `KNOWN_SILENT`, each with its reason; a new one fails the bench. The table is empty now. `tests/test_recovery_cases.py` runs it on 400 scans in every PR.

## Result (main plus RAW-SILENT-READS, 3000 scans, release CLI, 4 vCPU)

| case | damage | outcome | exit | key | reads |
|---|---|---|---|---|---|
| C1 | file cut at 90 % | partial | 3 | warn.raw.eventsRefused | info, items and convert partial |
| C2 | file cut at 50 % | refused | 4 | err.file.rawTruncated | all three refused |
| C3 | file cut at 10 % | refused | 4 | err.file.rawTruncated | all three refused |
| C4 | file cut to 4 KB (the head and nothing else) | refused | 4 | err.file.rawTruncated | all three refused |
| C5 | file cut to zero bytes | refused | 4 | err.file.empty | all three refused |
| J1 | 4 KB of junk at 97 % (the scan trailer) | partial | 3 | warn.raw.headerDamaged | info, items and convert partial |
| J2 | 4 KB of junk at 50 % | partial | 3 | warn.raw.damaged | info, items and convert partial |
| J3 | 4 KB of junk at 10 % | partial | 3 | warn.raw.damaged | info, items and convert partial |
| J4 | 64 bytes of junk at 2 % | same | 0 |  | all three same (the bytes fall in a peak list that stays plausible) |
| J5 | the head of the file is junk | refused | 4 | err.file.notThisFormat | all three refused |
| J6 | 4 KB of junk at 85 % (the scan events) | partial | 3 | warn.raw.damaged | info, items and convert partial |
| J7 | 4 KB of junk over the run header | partial | 3 | warn.raw.headerRebuilt | info, items and convert partial |
| J8 | 4 KB of zeros over the last entries of the scan index | partial | 3 | warn.raw.damaged | info, items and convert partial |
| R1 | same name, other content, same size and time | same | 0 |  | all three same |
| R2 | same name, other content, other size | refused | 4 | err.file.rawTruncated | all three refused |
| I1 to I5 | cache entry cut, empty, with junk, of another file, without its record | same | 0 |  | info and items same |
| K1, K2 | call stopped (SIGKILL) while it builds the index, or at once | same | 0 |  | info and items same |
| U1 | cache folder is a file (cannot be written) | same | 0 |  | info and items same |

Reading the table:

- A file cut at 90 % reads in part (`file info` and `file convert` exit 3 and say 897 of 1500 spectra for the 1500-scan file); a cut at 50 % or less loses the scan index and is refused with `err.file.rawTruncated`. Both end with a clear error and a repaired file that reads whole.
- A cache entry that is cut, empty, damaged in the middle, from another file or without its completeness record is rebuilt with `warn.cache.stale`, and the answer is the reference. A call stopped half way leaves nothing the next call trusts. A cache path that is a file gives the answer with a `warn.cache.unusable` line and no cache.
- Junk inside the scan data is found when it breaks a structure (`warn.raw.damaged`). Junk in the scan events (J6) and in the scan trailer (J1) has no checksum, so the reader judges the values. All three reads exit 3 with the same key.
  - A scan event whose codes are mostly ones nobody defines, or whose precursor or energy is no number in a mass range, leaves that scan without points (`warn.raw.damaged`).
  - A trailer float that is not finite, above 1e30 or nonzero below 1e-9 is left out of the header and named (`warn.raw.headerDamaged`). Real Orbitrap, ion trap and TSQ trailers of 54 files never go under 4e-6.
- Zero bytes in the scan index (J8): a scan whose entry has no m/z range, no offset or a time that falls back keeps its row with no points and is counted (`robust::misplaced`). Zeros over the current or the base peak alone are not seen: a real entry may hold them.
- Junk in the run header (J7) is judged against the streams around it (`crates/vendor/opentfraw/src/reader/run_check.rs`). In every real file read so far the scan index ends exactly where the next stream starts.
  - When the count of the header is not the one of a sound index (times rising, m/z ranges ordered, offsets in the file), the scan numbers, the times and the m/z range of the run come from the index: every scan is read and the cause is `warn.raw.headerRebuilt`.
  - When the index is damaged too, the file is refused (`err.file.rawDamaged`). So it is with an event count of zero over a table that holds an event per scan.
  - An error log address after the scan events loses the trailer values only: every scan is read and counted as a damaged header (`warn.raw.headerDamaged`).
  - Junk over the names and paths between the scan numbers and the addresses changes no scan and says nothing.
- A cut after the scans takes the detectors that follow them (UV, diode array, pressure). Every scan is read, the exit code is 3 and the cause is `warn.raw.detectorLost` with the number of detectors not read. A detector whose layout is damaged counts the same way.
- `file items`, `file index` and `file channels` are in `partial_read::PARTIAL` like `file info`: a cut or damaged file gives the whole answer on stdout and exit 3 with the counts on stderr. The catalog lists exit 3 for all three.

## What the bench found

The cause of a partial read changed after the first call that used an index cache: the first read said `warn.raw.eventsRefused` and the next one, served from the entry, said `warn.file.truncated` in `read_report`. `partial_read::static_cause` kept its own list of causes and lacked the Thermo event table, the Waters record width and the two Bruker causes. It now uses `readers::cause_key`, the list the readers share; `every_cause_of_a_reader_comes_back_from_the_cache_sidecar` holds it.

RAW-SILENT-READS (#6105) closed the two silent reads the bench had found, and the bench found more on the way. The sidecar of a cached index kept the declared and read counts and the cause, and lost the damaged headers (J1 read from the cache said `complete`): it has a fourth line now (`traces headers`), and the line printed from the cache is the one of the first read. A scan sweep with 4 KB of junk every 9 kB showed the scan events silent too: J6.

## Not covered

OPFS quota, a cancel and retry inside a worker, the low-memory fallback of the site and the 1, 2 and 4 worker comparison on a tablet need a browser. The native low-memory fallback of the parallel index is held by `a_cap_too_small_for_the_decoders_falls_back_to_the_serial_build_with_the_same_bytes` (`mzlab-core/tests/mzidx_par.rs`). Other vendors are not damaged here; `tools/tolerance_sweep.py` does that on library files.
