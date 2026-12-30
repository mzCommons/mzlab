#!/bin/sh
# Builds tests/fuzz/corpus/<target>/ from the synthetic files of the repository (no laboratory data): the golden mzML/mzidx, the `.wiff` pairs of tools/wiff_riferimento.py
# and, for the targets of the readers modules, the runs of the reader tests (crates/mzlab-lettori/examples/fuzz_seeds.rs).
# Used by .github/workflows/fuzz.yml and by hand before `cargo +nightly fuzz run --fuzz-dir . <target>` from tests/fuzz/.
set -eu
cd "$(dirname "$0")"
C=corpus
G=../golden/ref/msntree_rotta
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
for t in ole xmltree_methodinfo mzmlhead idxread raw wiff mzlib_msp_mgf archives structures tables plans lettori_mzpeak; do mkdir -p "$C/$t"; done
python3 ../../tools/wiff_riferimento.py "$W" >/dev/null
for f in one two serie prodotto variante; do
  [ -f "$W/$f.wiff" ] || continue
  cp "$W/$f.wiff" "$C/ole/$f.wiff"
  cp "$W/$f.wiff" "$C/xmltree_methodinfo/$f.wiff"
  if [ -f "$W/$f.wiff.scan" ]; then
    # u32 LE length of the .wiff, the .wiff, the .wiff.scan
    python3 - "$W/$f.wiff" "$W/$f.wiff.scan" "$C/wiff/$f.bin" <<'P'
import struct, sys
w, s = open(sys.argv[1], "rb").read(), open(sys.argv[2], "rb").read()
open(sys.argv[3], "wb").write(struct.pack("<I", len(w)) + w + s)
P
  fi
done
cp "$G/msn.mzML" "$C/mzmlhead/msn.mzML"
cp "$G/msn.mzML" "$C/xmltree_methodinfo/msn.mzML"
cp "$G/msn.mzidx" "$C/idxread/msn.mzidx"
# the readers of the vendor files: whole small runs, each one opened by `cargo test --test fuzz_readers`
cargo run -q --manifest-path ../../Cargo.toml -p mzlab-lettori --example fuzz_seeds -- "$PWD/$C" "$W"
cargo run -q --manifest-path ../../Cargo.toml -p mzlab-lettori --example thermo_synthetic -- "$PWD/$C/lettori_thermo/orbitrap.raw" --scans 6 --peaks 12 --bins 8 --ms2 2 --ms2-peaks 8 --trailer 40 --dda
mkdir -p "$C/lettori_hdf5"
cp ../../crates/mzlab-lettori/tests/data/hdf5/synth.mz5 ../../crates/mzlab-lettori/tests/data/hdf5/synth.mzMLb ../../crates/mzlab-lettori/tests/data/hdf5/synth_zstd.mzMLb "$C/lettori_hdf5/"
# the header of a Thermo `.raw` (Finnigan, UTF-16): the fuzzer grows the rest
printf '\001\241F\000i\000n\000n\000i\000g\000a\000n\000' >"$C/raw/header.raw"
# format byte (0 MSP, 1 MGF) and a record each
printf '\000Name: A\nPrecursorMZ: 100.5\nNum Peaks: 2\n50 10\n60 20\n\n' >"$C/mzlib_msp_mgf/a.msp"
printf '\001BEGIN IONS\nPEPMASS=100.5\n50 10\n60 20\nEND IONS\n' >"$C/mzlib_msp_mgf/a.mgf"
# the synthetic mzPeak archives of the reader tests (point, chunked and zstd layouts)
cp ../../crates/mzlab-lettori/tests/data/mzpeak/synth_point.mzpeak ../../crates/mzlab-lettori/tests/data/mzpeak/synth_chunked.mzpeak ../../crates/mzlab-lettori/tests/data/mzpeak/synth_zstd.mzpeak "$C/lettori_mzpeak/"
# the files that are not spectra (tests/fuzz/ingressi_text.rs): the first byte picks the reader, the rest is a small invented file
python3 - "$C" <<'P'
import io, json, sys, zipfile
from pathlib import Path
c = Path(sys.argv[1])
z = io.BytesIO()
with zipfile.ZipFile(z, "w", zipfile.ZIP_DEFLATED) as f:
    f.writestr("a/one.mzML", "<mzML/>" * 50)
    f.writestr("two.csv", "a,b\n1,2\n")
mol = "\n  test\n\n  2  1  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0\n    1.5000    0.0000    0.0000 O   0  0\n  1  2  1  0\nM  END\n"
plan = {"format": "mzflow/2", "inputs": [{"name": "a.mzML", "type": "raw"}], "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:a.mzML"]}}]}
quant = "row ID,row m/z,row retention time,a.mzML Peak area\n1,100.5,1.25,2000\n2,200.25,2.5,3000\n"
seeds = {
    "archives": {0: z.getvalue(), 1: json.dumps({"schema": "mzpack/1", "parts": [], "files": []})},
    "structures": {0: "C1CC(=O)N[C@@H]1c2ccccc2", 1: mol, 2: '{"atoms":[{"el":"C"},{"el":"O"}],"bonds":[[0,1,1]]}', 3: mol, 4: "CC(=O)Oc1ccccc1C(=O)O", 5: mol},
    "tables": {
        2: "name,formula,mz\nA,C6H12O6,181.07\n", 3: quant, 4: "Alignment ID\tAverage Rt(min)\tAverage Mz\n0\t1.25\t100.5\n",
        5: "BEGIN IONS\nFEATURE_ID=1\nPEPMASS=100.5\nMSLEVEL=2\n50 10\n60 20\nEND IONS\n", 6: "[]", 7: "A 100.5\n", 8: "name,q1,q3\nA,100.5,50.2\n", 9: "name,Q1,Q3,RT\nA,100.5,50.2,1.5\n",
    },
    "plans": {
        0: json.dumps(plan), 1: json.dumps({"text": "file,role\na.mzML,sample\n"}), 2: '{"schema":"samples/1","columns":[],"samples":[]}', 3: '{"schema":"design/1"}',
        4: "time,B\n0,5\n10,95\n", 5: "\x01\xa1F\0i\0n\0n\0i\0g\0a\0n\0", 6: "C6H12O6", 7: '{"schema":"molecules/1","molecules":[]}', 8: "C0-20 H0-40 O0-10",
    },
}
for target, d in seeds.items():
    for k, v in d.items():
        (c / target / f"seed{k}").write_bytes(bytes([k]) + (v if isinstance(v, bytes) else v.encode("latin-1")))
P
