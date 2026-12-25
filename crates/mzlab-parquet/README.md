# mzlab-parquet

A minimal read-only Apache Parquet reader, written from the format specification: footer, schema, pages, the common encodings and codecs.
No Arrow, no C library. It reads by byte ranges, so a file is never loaded whole, and every size of the file is checked first.
`mzlab-lettori` uses it to read mzPeak files.
