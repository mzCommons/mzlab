# Index of a very large SCIEX profile run (`readers_heavy.rs`)
A SWATH run of a TripleTOF or ZenoTOF saved as profile packs a point in about 2 bytes. The index takes 16 (m/z in 64 bits, a count in 32, the number of the scan) and the scratch file of the build 20 more. A `.wiff.scan` of 4.5 GB made an index above 30 GB, with as much again in scratch while it was built.

- **Rule**: when the profile points of a SCIEX sample would make an index above 4 GiB (`MOST`), its scans are read as centroids and the index holds those. The points are estimated from 64 equally spaced scans and the bytes of all the blocks, and nothing is decoded when the blocks are too few to matter. The rule looks at the file, never at the free disk: the site, the app and the CLI read one file one way.
- **How**: `readers_heavy::fitted(reader)` wraps the reader (`Centroidato::only_heavy`), sample by sample. Every place that opens a dataset for its index, its spectra or its early traces calls it: `Members::open`, `build_mzidx_native` and `natives_xic.rs` (site), `Shape::of` (app), `flow_pace_reader.rs`, `extract.rs` and `raw_xic_direct.rs` (CLI). A new place must call it too, or its spectra differ from the index.
- **What keeps the profile**: every export of the scans. `file convert --peaks file`, «Download mzML» (`native_to_mzml`, `Shape::whole`).
- **What it says**: `Losses::reduced`, key `warn.profile.reduced`, on the row of the file, on stderr of the CLI and in the `read_report` of `file info`. The read is complete (exit 0). The index keeps the parameters in `source.centroids`.
- **Room**: before a scan is decoded, `disk_bytes` tells what the index and the scratch file take. Less room than that ends in `err.run.output` (app, CLI) or `error.quota` (site), with both numbers.
- **Threshold**: 1.2 sigma (`readers_heavy::picking`), not the usual 3. A TOF counts few ions for a fragment and the index keeps no profile to look at again. `pepdia` takes the same value on a profile index.
- **Threads**: the app and the CLI reduce the scans on the decoder threads. The readers of one build share one estimate and the counts of the flagged centroids, each scan once (`Reader::share`, `readers_centroids/shared.rs`), and the base peaks of the profile go to the caller's reader for its BPC, so the index has the same bytes with any number of threads. The site has one thread for this.
- **Tests**: `crates/mzlab-cli/tests/wiff_heavy_index.rs` lowers the limit (`set_most`) on synthetic pairs.

## Centroids made from a profile index (`features`, Flow)
`centroids/index.rs` holds the profile points of one batch at a time (64 million points, 1 GB, in two flat arrays), so a larger file is read once per batch and the centroids do not depend on the batch.

`centroids/room.rs` counts the points of the centroid indexes alive at once against the memory budget of the computer (a quarter of the RAM): a build waits while the others hold it, one alone always runs, and the CLI hands the freed pages back after a large one.

`features` centroids a file once for its strong and weak peaks (`detect_both`).

Two public SWATH runs of 550-640 MB together (4 cores, 15 GB, 1 January 2027): `features` was killed for lack of memory, and now peaks at 3.5 GB, the peak of the larger file alone, in 425 s (570 s on one core before, the only way it ran).

## Measured (30 December 2026)
Public run of a TripleTOF 5600 (PXD002952, 32 windows, `.wiff.scan` of 4.5 GB), 4 cores: the index takes 3.7 GB and 7.6 minutes, with about as much scratch while it is built (one thread: about 12 minutes). As profile it was above 30 GB. The table compares 1,000 scans with the centroids of the maker (`msconvert`, `peakPicking vendor` as the first filter): the share of the maker's MS2 peaks with a peak of mzLab within 20 ppm, by rank of intensity in the scan.

| Threshold | Peaks per scan | Tallest 1 % | 1-3 % | 3-10 % | 10-30 % |
|---|---|---|---|---|---|
| 3 | 784 | 0.88 | 0.65 | 0.44 | 0.13 |
| 1.2 | 3,354 | 0.98 | 0.91 | 0.83 | 0.66 |

The median distance in m/z is 3 to 5 ppm, under the spacing of the profile points. The maker lists about 7,600 peaks per scan, most of a few counts. mzLab keeps heights and the maker areas, so the intensities differ by a factor.
On a ZenoTOF 7600 run, small enough to keep its profile, the centroids at threshold 3 are 0.4 ppm (MS1) and 1.4 ppm (MS2) from the maker's.
