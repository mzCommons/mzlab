# Opening an Agilent MassHunter folder

The standard and extended readers return the scan table after validating the index and reading the side files. Use the recorded time and TIC of each row. An empty scan can have a recorded TIC of zero. Selecting a centroid scan reads its own range in MSPeak.bin. Leave the existing handling of profiles, transitions, calibration and linked products to the reader. A matching time alone does not establish a parent.

The index still occupies its full space under the existing memory budget. The first transfer uses the browser's 256 KiB recognition window. Subsequent requests are at most 1 MiB. A host that checks cancellation on each read can stop between requests. A cancelled side file also stops the open. Other failures of optional members keep the existing warning. The worker's separate read-ahead can fetch more than a single selected scan.

## Synthetic measurement

Run the agilent_open_reads integration test in mzlab-core with the default features and again with estesi. The four starting scans come from agilent_synth::sample. Extend to 12,000 scans with copies of the first scan at 0.01 minute intervals. Encode with agilent_synth::encode. For the WASM measurement use only the two binary members and the optimized lettori-agilent module with in-memory byte arrays.

Five fresh Node processes gave the following median times after module initialization. The first open and index took 81.7 ms, a second index on the same handle 2.1 ms and the first selection 0.67 ms. The WASM callbacks read 2,208,160 index bytes in three transfers, no peak bytes at open and no bytes on the second index. Selecting scans 11999, 0, 3, 1 and 0 in that order fetched 48 and 262,144 bytes, then used the retained window three times. Linear memory after the selections was 32 MiB. The optimized module was 570,012 bytes.

These are reader measurements. Browser storage latency, application scheduling, full indexing time, peak process memory, physical devices and cancellation during CPU decoding remain unmeasured.
