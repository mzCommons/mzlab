# imzML reader (`.imzML` + `.ibd`, mass spectrometry images)

`crates/mzlab-lettori/src/open/imzml.rs` (feature `aperti`, same `.wasm` module). Registry entry `imzml`. Public format (imzml.org): an mzML whose arrays are in a second file with the same name.

## The two files
- The `.imzML` is an mzML 1.1. Each `<binaryDataArray>` has no data of its own: IMS:1000102 is the offset in the `.ibd`, IMS:1000103 the number of values, IMS:1000104 the bytes. Type and compression are often in a param group of the header.
- The `.ibd` starts with a UUID of 16 bytes, also in the XML (IMS:1000080). Then come the arrays, little endian.
- «Continuous» files give every pixel the same m/z array, «processed» files one each. The reader follows the offsets, so the two need no separate code.

## How it is read
- The XML goes to the mzML reader (`mzml_numpress.rs` `open_data`). `Ibd` (trait `Externals`, helpers in `open/external.rs`, shared with mzMLb) puts the arrays of the one spectrum asked for back inline. Nothing is expanded as a whole.
- Types: 32 and 64-bit floats and integers, under the PSI-MS terms or the first imaging ones. 8 and 16-bit integers are widened to 32 bits. zlib is read, except on 8 and 16-bit arrays.
- `defaultArrayLength` is 0 in many files: it takes the length of the first array.
- One m/z several times in a row is data here, as in the other open formats (`readers_finite.rs` `open_arrays`).
- The terms of `fileContent` about the `.ibd` (layout, UUID, checksum) stay out of the mzML written: it has no `.ibd`.
- Position of the pixel (IMS:1000050, IMS:1000051): kept with each spectrum, as a user parameter in the mzML written. The section (IMS:1000052) stays too, and the size of a pixel as a parameter of the run. The image of an ion over them: `ion-image.md`.
- An image states no retention time: `warn.file.noTimes`.

## What is refused, what is counted
- One file without the other: `err.file.imzmlPair`. An imzML renamed `.mzML` gives the same error for each spectrum (`mzml/build.rs`): it never reads as empty spectra.
- UUID of another image: `err.file.imzmlOther`. RAW2IMZML writes the UUID as MS:1000080: it is read too. The first bytes may be in the order of a Windows GUID. No UUID, or one of zeros, is accepted.
- Arrays declared longer than they are (some MS/MS images of IMsol, #8560): when an array runs into the offset of the next one, each ends where the next starts, if the m/z and the intensities of the pixel then have as many values (`overlap`, `room`). The spectrum written says it: `array length corrected`. Files with right lengths take no part in this.
- `.ibd` cut short: the pixels whose arrays are whole are read, the others count as missing (`Externals::leave_out`, exit 3). The same for an `.ibd` that ends in zeros, when all the arrays of a pixel lie in them (`Ibd::written`): m/z are never all zero. Zeros over intensities alone are an empty pixel.

## The pair
- One rule, `crates/mzlab-lettori/src/pair.rs` (`Half::Imzml`, `Half::Ibd`): same folder, same name, any case. The `.imzML` leads, the `.ibd` is no run of its own.
- CLI and MCP: either file is enough, the other is found beside it (`flow_set.rs`). `file pair` tells which one is missing. App: the same (`opening.rs`); only `.imzML` is associated with a double click, `.ibd` is also a database file.
- Site: `imzml-pair.js` pairs the files of one loading (`shell.js` `upload0`). The `.ibd` travels on its `.imzML` (`mzlabParts`, `nativo.js` `members`). A page cannot read the file beside the one chosen: the message asks for both. A zip or a folder with both opens.

## Tests
- `tests/open_imzml.rs` on images made in the test (`tests/common_imzml`), also seeds of the fuzz target `lettori_imzml` and of `reader_mutations.rs`.
- `tests/test_lettori_parita_imzml.py`: site and CLI write the same mzML. `tests/test_imzml_pair.py`: the pairing of the page. `tests_e2e/e2e_imzml.py`: the two files, a folder, a zip, one half alone, a foreign `.ibd`.
- Checked by hand on public images from nine writers (Cardinal, SCiLS Lab, IMsol, pyimzML, MassWolf, MALDIquantForeign, RAW2IMZML, MassLynx, ProteoWizard), some with a shortened `.ibd`: every spectrum read is equal to what `pyimzML` reads.
