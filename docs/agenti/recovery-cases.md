# Recovery cases: broken files, stale indexes, stopped calls

`tools/recovery_cases.py` damages a synthetic Thermo `.raw` in 20 ways and says what the CLI does with each. It is the shared bench for the open recovery items of RAW-OPEN (#4770), WASM-PERF-AUDIT (#5457) and DESIGN-RECORD-PERFORMANCE (#5743): a clear, recoverable error and no poisoned cache. Native CLI only. Nothing here covers the site (OPFS quota, a cancel in a worker, a tablet); those cases need a browser and stay in the issues.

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

Outcomes per read: `same`, `partial` (exit 3 with a `warn.*` key), `refused` (non-zero exit with an `err.*` key). The failing ones: `crash` (a signal or exit 7), `poisoned`, `unnamed` (a non-zero exit with no key) and `silent` (exit 0, other data). Exit 1 when a case fails. The only silent reads allowed are the ones in `KNOWN_SILENT`, each with its reason; a new one fails the bench. `tests/test_recovery_cases.py` runs it on 400 scans in every PR.

## Result (main at 320c408 plus the fix below, 3000 scans, 5.4 MB, release CLI, 4 vCPU)

| case | damage | outcome | exit | key | reads |
|---|---|---|---|---|---|
| C1 | file cut at 90 % | silent | 0 |  | info partial, items silent, convert partial |
| C2 | file cut at 50 % | refused | 4 | err.file.rawTruncated | info refused, items refused, convert refused |
| C3 | file cut at 10 % | refused | 4 | err.file.rawTruncated | info refused, items refused, convert refused |
| C4 | file cut to 4 KB (the head and nothing else) | refused | 4 | err.file.rawTruncated | info refused, items refused, convert refused |
| C5 | file cut to zero bytes | refused | 4 | err.file.empty | info refused, items refused, convert refused |
| J1 | 4 KB of junk at 97 % | partial | 3 | warn.raw.headerDamaged | info same, items same, convert partial |
| J2 | 4 KB of junk at 50 % | partial | 3 | warn.raw.damaged | info partial, items same, convert partial |
| J3 | 4 KB of junk at 10 % | partial | 3 | warn.raw.damaged | info partial, items same, convert partial |
| J4 | 64 bytes of junk at 2 % | same | 0 |  | info same, items same, convert same |
| J5 | the head of the file is junk | refused | 4 | err.file.notThisFormat | info refused, items refused, convert refused |
| R1 | same name, other content, same size and time | same | 0 |  | info same, items same, convert same |
| R2 | same name, other content, other size | refused | 4 | err.file.rawTruncated | info refused, items refused, convert refused |
| I1 | index entry cut to half | same | 0 |  | info same, items same |
| I2 | index entry empty | same | 0 |  | info same, items same |
| I3 | index entry with junk in the middle | same | 0 |  | info same, items same |
| I4 | index entry of another file under this key | same | 0 |  | info same, items same |
| I5 | index entry without its completeness record | same | 0 |  | info same, items same |
| K1 | call stopped (SIGKILL) while it builds the index | same | 0 |  | info same, items same |
| K2 | call stopped (SIGKILL) at once | same | 0 |  | info same, items same |
| U1 | cache folder is a file (cannot be written) | same | 0 |  | info same, items same |

Reading the table:

- A file cut at 90 % reads in part (`file info` and `file convert` exit 3 and say 897 of 1500 spectra for the 1500-scan file); a cut at 50 % or less loses the scan index and is refused with `err.file.rawTruncated`. Both end with a clear error and a repaired file that reads whole.
- A cache entry that is cut, empty, damaged in the middle, from another file or without its completeness record is rebuilt with `warn.cache.stale`, and the answer is the reference. A call stopped half way leaves nothing the next call trusts. A cache path that is a file gives the answer with a `warn.cache.unusable` line and no cache.
- Junk inside the scan data is found when it breaks a structure (`warn.raw.damaged`, `warn.raw.headerDamaged`, exit 3). Where it hits peak intensities or the end of the file (the scan index and trailers) no checksum covers it and the values are read as written. That is J1 in `KNOWN_SILENT`.
- `file items` and `file index` exit 0 on the 90 % cut: they are not in `partial_read::PARTIAL`, and `items` lists the declared scans. That is C1 in `KNOWN_SILENT`.

## What the bench found

The cause of a partial read changed after the first call that used an index cache: the first read said `warn.raw.eventsRefused` and the next one, served from the entry, said `warn.file.truncated` in `read_report`. `partial_read::static_cause` kept its own list of causes and lacked the Thermo event table, the Waters record width and the two Bruker causes. It now uses `readers::cause_key`, the list the readers share; `every_cause_of_a_reader_comes_back_from_the_cache_sidecar` holds it.

## Not covered

OPFS quota, a cancel and retry inside a worker, the low-memory fallback of the site and the 1, 2 and 4 worker comparison on a tablet need a browser. The native low-memory fallback of the parallel index is held by `a_cap_too_small_for_the_decoders_falls_back_to_the_serial_build_with_the_same_bytes` (`mzlab-core/tests/mzidx_par.rs`). Other vendors are not damaged here; `tools/tolerance_sweep.py` does that on library files.
