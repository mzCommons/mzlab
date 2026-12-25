# How much of a file the readers use

`tools/byte_use.py` says, for each file, which bytes change something in what mzLab gives and which do not, with the place and the name of the structure. It is a tool for who works on the readers: nothing of it is in the site or the app, and the published readers are not touched.

It does not trace the code. It changes the bytes of one field in every record at once, opens the file again with the readers of the app and compares the result: list of scans, spectra, scan headers, scan extras, traces, optical data, method and mzML header, log series, losses. A field that changes nothing under any of the patterns (all bits, lowest bit, highest bit, zero) is not used.

```
cargo build --release -p mzlab-lettori --example byte_use
python3 tools/byte_use.py measure FILE... --out DIR     # one JSON per file
python3 tools/byte_use.py report DIR [--json] [--all]
```

The reports name the files and count their bytes: those of private files go to the private data repository.

## The classes
- **used**: changing it changes the result (the letters say which part), or the file no longer opens.
- **read, not used**: some code reads the bytes, and nothing of them comes out. Only fields with different values are in this class.
- **never read**: no code asks for them.
- **zero** and **same**: not used, but all zero, or one value in every record. They cannot hide anything that changes from scan to scan.

A field in the class "read, not used" is a question, not a defect. Before opening an issue check that the value is not a copy of one already used (scan numbers, addresses, the events of the method), and that it means something to who reads the data.

"Used" is not "well placed". A value that only lands in the list of all the method fields counts as used, even when the page does not show it where the user looks for it.

## The maps
| Format | Map | File |
|---|---|---|
| Thermo `.raw` 57 to 66 | every field of every block | `byte_use_thermo.py`, on the walker of `raw_layout_check.py` |
| SQLite (`.tdf`, `.tsf`) | table and column | `byte_use_sqlite.py` |
| Waters `_FUNCnnn.STS`, `.EE` | column | `byte_use_maps.py` |
| OLE (`.wiff`, `.lcd`, `.qgd`) | stream | `byte_use_containers.py` |
| other members of a run folder | the member | `byte_use_maps.py` |

A stream or a member with no finer map is first changed whole. If that changes something, bytes taken at random are changed one by one, and the share that counts is the estimate (about 1,000 bytes in a file, `--sample`; the same bytes at every run). The JSON lists the ones that did nothing (`sample.left`: member, offset, value), which is where to start a finer map.

## What the harness does to be fair
- A Thermo file has a checksum of its first 10 MiB. It is computed again after each change, or every byte would count as used for the notice "changed file" alone. For the same reason "read" says nothing below 10 MiB.
- The hash of the file is given as a constant, and every SHA-1 and SHA-256 in the method document is blanked: a hash changes with any byte and says nothing about it.
- In a file with a map of fields the first 300 scans of a sample are decoded at each try (`--scans`); in the others all of them.
- Points that the reader leaves out when it sums a frame of ion mobility count as not used: they are weak points, not lost fields.

## When to run it
After a change to a reader, on the files of the format; on a new version of a format, to see what is new in it. What is known not to be read, field by field, is in `raw-not-extracted.md`.
