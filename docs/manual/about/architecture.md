# How mzLab is built

mzLab is one engine used by three programs.

| Program | What it is | Where the engine runs |
|---|---|---|
| Site | plain HTML and JavaScript, no server | in your browser, as WebAssembly in background workers |
| Desktop app | the same page in a window | natively, with memory-mapped files and threads |
| `mzlab-cli` | a terminal program | natively, the same code as the app |

## One engine, same results

All calculation is written in Rust: file readers, chromatograms, peak detection, isotope patterns, feature tables, mzML writing. The page only draws and asks. Because the three programs run the same code, a number computed in the site and the same number computed by `mzlab-cli` agree. The project tests this: every function has a test that compares the output of the browser build and of the native build byte for byte, and a function that exists in only one of them counts as unfinished.

The page holds no calculation of its own, so a result never depends on how it was drawn.

## From file to screen

1. A reader opens the instrument file (mzML, Thermo, SCIEX, Agilent, Waters, Shimadzu, Bruker) and presents every format in the same way: a list of scans with their time, level and peaks.
2. For large files an index of the scans is built once and kept, so later views read only the blocks they need. Your files stay on your disk: the site reads them in place and keeps only the index in the browser's storage.
3. The engine answers the questions the page asks: the TIC, the XIC of an m/z, the spectrum of a scan, the integral of a peak.
4. The page draws the answer. Every error comes back as a coded message, translated into the language of the interface.

## Reproducible

- Automatic choices (the parameters of a feature table, a peak edge, a centroiding decision) are logged with their reason, and the command line writes them beside the result.
- mzML written by mzLab is always indexed and complete, the same bytes from the site, the app and the CLI.
- The program is open source (MIT license): the code at [github.com/mzCommons/mzlab](https://github.com/mzCommons/mzlab) is what runs on the site.

## Privacy

Nothing leaves your computer ([Privacy](privacy.md)): the engine runs where the file is.

## For agents

`mzlab-cli` is built to be driven by programs: stable JSON keys, distinct exit codes, data on stdout, and a machine-readable catalog of commands. See [mzlab-cli](../cli/index.md) and [AI assistants (MCP)](../cli/mcp.md).

## For contributors

The [architecture decisions and reader exercise](https://github.com/mzCommons/mzlab/blob/main/docs/adr/README.md) trace an ANDI-MS file from the browser and command line to the Rust reader. They explain how to check units, local storage and reproducibility with public examples.
