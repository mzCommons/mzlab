#!/usr/bin/env python3
"""Writes the small synthetic mzMLb, mz5, `.mbi`, `.iarc` and TofDaq `.h5` files of crates/mzlab-lettori/tests/data/hdf5 with h5py (an HDF5 writer that is not ours), values invented by formula.
Usage: python3 tests/hdf5_fixtures.py [OUT_DIR]   (needs h5py and numpy, and hdf5plugin for the zstd file; the files are committed, this script only regenerates them)."""
import sys
from pathlib import Path

import h5py
import numpy as np

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "crates/mzlab-lettori/tests/data/hdf5"


def mz(k, n):
    return 100.0 + 10.0 * k + 0.25 * np.arange(n)


def inten(k, n):
    return (1000.0 + k + np.arange(n)).astype("float32")


def xml(counts, ext_mz, ext_int, kind_mz="MS:1000523", kind_int="MS:1000521"):
    def arr(acc, name, kind, kname, ds, off, n, unit=""):
        return (
            f'<binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="{kind}" name="{kname}" value=""/>'
            f'<cvParam cvRef="MS" accession="MS:1000574" name="zlib compression" value=""/>'
            f'<cvParam cvRef="MS" accession="MS:1002841" name="external HDF5 dataset" value="{ds}"/>'
            f'<cvParam cvRef="MS" accession="MS:1002843" name="external array length" value="{n}"/>'
            f'<cvParam cvRef="MS" accession="MS:1002842" name="external offset" value="{off}"/>'
            f'<cvParam cvRef="MS" accession="{acc}" name="{name}" value=""/><binary/></binaryDataArray>'
        )

    spectra, off = [], 0
    for k, n in enumerate(counts):
        spectra.append(
            f'<spectrum index="{k}" id="scan={k + 1}" defaultArrayLength="{n}">'
            '<cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/>'
            '<cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum" value=""/>'
            '<cvParam cvRef="MS" accession="MS:1000130" name="positive scan" value=""/>'
            f'<scanList count="1"><cvParam cvRef="MS" accession="MS:1000795" name="no combination" value=""/><scan>'
            f'<cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{0.5 * (k + 1)}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>'
            '</scan></scanList>'
            f'<binaryDataArrayList count="2">{arr("MS:1000514", "m/z array", kind_mz, "64-bit float", ext_mz, off, n)}'
            f'{arr("MS:1000515", "intensity array", kind_int, "32-bit float", ext_int, off, n)}</binaryDataArrayList></spectrum>'
        )
        off += n
    tic = (
        '<chromatogram index="0" id="TIC" defaultArrayLength="6"><cvParam cvRef="MS" accession="MS:1000235" name="total ion current chromatogram" value=""/>'
        '<binaryDataArrayList count="2"><binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float" value=""/>'
        '<cvParam cvRef="MS" accession="MS:1002841" name="external HDF5 dataset" value="chromatogram_MS_1000595_double"/>'
        '<cvParam cvRef="MS" accession="MS:1002843" name="external array length" value="6"/><cvParam cvRef="MS" accession="MS:1002842" name="external offset" value="0"/>'
        '<cvParam cvRef="MS" accession="MS:1000595" name="time array" value="" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/><binary/></binaryDataArray>'
        '<binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="MS:1000521" name="32-bit float" value=""/>'
        '<cvParam cvRef="MS" accession="MS:1002841" name="external HDF5 dataset" value="chromatogram_MS_1000515_float"/>'
        '<cvParam cvRef="MS" accession="MS:1002843" name="external array length" value="6"/><cvParam cvRef="MS" accession="MS:1002842" name="external offset" value="0"/>'
        '<cvParam cvRef="MS" accession="MS:1000515" name="intensity array" value="" unitCvRef="MS" unitAccession="MS:1000131" unitName="number of detector counts"/><binary/></binaryDataArray>'
        '</binaryDataArrayList></chromatogram>'
    )
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" id="synthetic" version="1.1.0">'
        '<cvList count="2"><cv id="MS" fullName="MS" version="4.1" URI="x"/><cv id="UO" fullName="UO" version="1" URI="x"/></cvList>'
        '<fileDescription><fileContent><cvParam cvRef="MS" accession="MS:1000579" name="MS1 spectrum" value=""/></fileContent></fileDescription>'
        '<softwareList count="1"><software id="s" version="1"><cvParam cvRef="MS" accession="MS:1000799" name="custom unreleased software tool" value="synthetic"/></software></softwareList>'
        '<instrumentConfigurationList count="1"><instrumentConfiguration id="IC"><cvParam cvRef="MS" accession="MS:1000031" name="instrument model" value=""/></instrumentConfiguration></instrumentConfigurationList>'
        '<dataProcessingList count="1"><dataProcessing id="dp"><processingMethod order="0" softwareRef="s"><cvParam cvRef="MS" accession="MS:1000544" name="Conversion to mzML" value=""/></processingMethod></dataProcessing></dataProcessingList>'
        f'<run id="run" defaultInstrumentConfigurationRef="IC"><spectrumList count="{len(counts)}" defaultDataProcessingRef="dp">'
        + "".join(spectra)
        + '</spectrumList><chromatogramList count="1" defaultDataProcessingRef="dp">'
        + tic
        + '</chromatogramList></run></mzML>'
    )


def write(path, counts, chunk=None, mz_type="<f8", big=False, zstd=False):
    n = sum(counts)
    allmz = np.concatenate([mz(k, c) for k, c in enumerate(counts)]).astype(mz_type)
    allint = np.concatenate([inten(k, c) for k, c in enumerate(counts)])
    text = np.frombuffer(xml(counts, "spectrum_MS_1000514_double", "spectrum_MS_1000515_float").encode(), dtype="int8")
    zip_opts = dict(compression="gzip", shuffle=True, fletcher32=True) if chunk else {}
    if zstd:
        import hdf5plugin  # the Zstandard filter (id 32015) as the mzMLb writers of ProteoWizard and pwiz-based tools use it

        zip_opts = dict(**hdf5plugin.Zstd(clevel=3), shuffle=True)
    with h5py.File(path, "w") as f:
        f.create_dataset("mzML", data=text, chunks=(max(1, min(len(text), 4096)),) if chunk else None, compression="gzip" if chunk else None, fletcher32=bool(chunk))
        f["mzML"].attrs["version"] = np.bytes_("mzMLb 1.0")
        f.create_dataset("spectrum_MS_1000514_double", data=allmz, chunks=(chunk,) if chunk else None, **zip_opts)
        f.create_dataset("spectrum_MS_1000515_float", data=allint, chunks=(chunk,) if chunk else None, **zip_opts)
        f.create_dataset("chromatogram_MS_1000595_double", data=0.5 * np.arange(1, 7), chunks=(4,) if chunk else None, **zip_opts)
        f.create_dataset("chromatogram_MS_1000515_float", data=(100.0 * np.arange(1, 7)).astype("float32"), chunks=(4,) if chunk else None, **zip_opts)
    return n


def mz5(path, counts, delta=True):
    """A small mz5 file: the tables the reader needs with strings of variable length. h5py cannot write lists of records, so the lists of a spectrum (scans, precursors) are left out."""
    vs = h5py.string_dtype()
    span = np.dtype([(k, "<u4") for k in ("cvstart", "cvend", "usrstart", "usrend", "refstart", "refend")])

    def params(cv=(0, 0)):
        p = np.zeros((), dtype=span)
        p["cvstart"], p["cvend"] = cv
        return p

    terms = [("", "??", 0), ("ms level", "MS", 1000511), ("centroid spectrum", "MS", 1000127), ("m/z array", "MS", 1000514),
             ("intensity array", "MS", 1000515), ("total ion current chromatogram", "MS", 1000235), ("time array", "MS", 1000595), ("minute", "UO", 31)]
    cvs = [("1", 1, 0), ("", 2, 0), ("", 3, 0), ("", 4, 0), ("", 5, 0), ("", 6, 7)]
    ct = np.dtype([("name", vs), ("prefix", vs), ("accession", "<u4")])
    pt = np.dtype([("value", vs), ("cvRefID", "<u4"), ("uRefID", "<u4")])
    mt = np.dtype([("id", vs), ("spotID", vs), ("params", span), ("index", "<u4")])
    bt = np.dtype([("xParams", span), ("yParams", span)])
    lt = np.dtype([("id", vs), ("params", span), ("index", "<u4")])
    ends = np.cumsum(counts).astype("<u8")
    allmz = np.concatenate([mz(k, c) for k, c in enumerate(counts)])
    stored = allmz
    if delta:  # the first value of each spectrum is raw, the next ones are differences
        stored = np.concatenate([np.concatenate([[mz(k, c)[0]], np.diff(mz(k, c))]) if c else np.zeros(0) for k, c in enumerate(counts)])
    with h5py.File(path, "w") as f:
        f.create_dataset("FileInformation", data=np.array([(0, 10, 0, int(delta), 0)], dtype=[(k, "u1") for k in ("major", "minor", "didFiltering", "deltaMZ", "translateInten")]))
        f.create_dataset("CVReference", data=np.array(terms, dtype=ct))
        f.create_dataset("CVParam", data=np.array(cvs, dtype=pt))
        f.create_dataset("ControlledVocabulary", data=np.array([("MS", "PSI-MS", "4.1", "https://example.org/ms"), ("UO", "Units", "1", "https://example.org/uo")], dtype=[(k, vs) for k in ("id", "fullname", "version", "uri")]))
        f.create_dataset("Run", data=np.array([("run1",)], dtype=[("id", vs)]))
        meta = np.zeros(len(counts), dtype=mt)
        data = np.zeros(len(counts), dtype=bt)
        for k in range(len(counts)):
            meta[k] = (f"scan={k + 1}", "", params((0, 2)), k)
            data[k] = (params((2, 3)), params((3, 4)))
        f.create_dataset("SpectrumMetaData", data=meta)
        f.create_dataset("SpectrumListBinaryData", data=data)
        f.create_dataset("SpectrumIndex", data=ends)
        f.create_dataset("SpectrumMZ", data=stored)
        f.create_dataset("SpectrumIntensity", data=np.concatenate([inten(k, c) for k, c in enumerate(counts)]))
        f.create_dataset("ChromatogramList", data=np.array([("tic", params((4, 5)), 0)], dtype=lt))
        f.create_dataset("ChromatogramListBinaryData", data=np.array([(params((5, 6)), params((3, 4)))], dtype=bt))
        f.create_dataset("ChromatogramIndex", data=np.array([6], dtype="<u8"))
        f.create_dataset("ChomatogramTime", data=0.5 * np.arange(1, 7))
        f.create_dataset("ChromatogramIntensity", data=(100.0 * np.arange(1, 7)).astype("float32"))


# one scan: a list of stretches, each its first sample and its counts
MBI_FRAMES = [
    [[(30000, [2, 5, 1])], [], [(30001, [4, 0, 3]), (60000, [9])], [(60000, [1, 1])]],
    [[(20000, [7, 8])], [(20001, [6])], [], []],
    [[], [(45000, [10, 20, 30, 20, 10])], [], [(45002, [5])]],
]


def mbi(path, frames, plain=False):
    """A run of an ion-mobility instrument of MOBILion, invented numbers: the layout of docs/agenti/mobilion-mbi.md. `plain`: 64-bit numbers in one piece, no `rt-tic`,
    attributes that are numbers, a coded gate and a last frame without calibration."""
    kind = "int64" if plain else "int32"
    law = '{"slope": 0.5, "intercept": 1.0, "mz_residual_terms": [10.0, 2.0]}'
    with h5py.File(path, "w") as f:
        cubes, described = f.create_group("data-cubes"), f.create_group("data-description")
        run = described.create_group("global-description")
        for k, v in {
            "acq-ms-model": "Invented TOF 1", "acq-software-version": "Invented 1.0", "acq-timestamp": "2015-01-02 03:04:05.500000+00:00", "acq-num-frames": str(len(frames)),
            "adc-sample-rate": 2.0e9 if plain else "2.0e+09", "usr-name": "nobody", "smp-type": "", "readbacks": '{"Funnel.pressure": "2.5", "Heater.temperature": 40}',
        }.items():
            run.attrs[k] = v
        totals = []
        for n, scans in enumerate(frames, 1):
            g, gates, counts, sums, positions, starts = cubes.create_group(f"frame-{n}-data"), [], [], [], [], []
            for stretches in scans:
                gates.append(len(positions))
                starts.append(len(counts))
                sums.append(sum(sum(y) for _, y in stretches))
                for first, y in stretches:
                    positions.append((first, first + len(y)))
                    counts += y
            totals.append(sum(sums))
            for name, data, dtype in (("index-positions", gates, kind), ("index-counts", starts, kind), ("data-positions", np.array(positions).reshape(-1, 2), kind),
                                      ("data-counts", counts, "int32"), ("at-tic", sums, "int64"), ("trigger-timestamps", 0.001 * np.arange(len(scans)), "float64")):
                a = np.asarray(data, dtype=dtype)
                # a chunk holds one column of the table of the stretches in the first frame, both in the others
                chunks = None if plain else tuple(max(1, d - 1) if i == 0 else (1 if n == 1 else d) for i, d in enumerate(a.shape))
                g.create_dataset(name, data=a, chunks=chunks, compression=None if plain else "gzip")
            m = described.create_group(f"frame-{n}-metadata")
            energy = 0.0 if n % 2 else 20.0
            for k, v in {
                "cal-ms-traditional": "" if plain and n == len(frames) else law, "frm-polarity": "positive" if plain else "negative", "frm-start-time": 30.0 * n if plain else str(30.0 * (n - 1)),
                "frm-dt-period": "0.25", "frm-num-bin-dt": str(len(scans)), "frm-mux-gate": "1" if plain else "0", "frm-mux-sequence": "0110" if plain else "",
                "frm-collision-energy": "" if plain else '{"interval_ms": 1.0, "setpoints": [{"interval_count": 1, "collision_energy_v": %.1f}]}' % energy,
                "frm-method-state": '[{"canonical_name": "Guard.bias", "value": "5.0", "timestamp": 1.0}]',
            }.items():
                m.attrs[k] = v
        if not plain:
            f.create_dataset("rt-tic", data=np.array(totals, dtype="int64"), chunks=(2,), compression="gzip")


def tofwerk(path, writes, segments=1, blocks=1, mode=0, spectra="rows", last=None, ion="positive"):
    """A run of a TOFWERK analyser as TofDaq writes it, invented numbers (docs/agenti/tofwerk.md). `last`: the buffers of the last write that were measured; `spectra`: "rows",
    "sum" (only the spectrum of the whole run) or "" (only the areas of the peaks)."""
    buffers, samples = 3, 400
    p1, p2, p3 = 100.0, -50.0, 0.5
    i = np.arange(samples)
    axis = ((i - p2) / p1) ** 2 if mode != 5 else 1.0 + 0.1 * i
    y = np.zeros((writes, buffers, segments, samples), dtype="float32")
    for w in range(writes):
        for b in range(buffers if last is None or w < writes - 1 else last):
            for s in range(segments):
                n = w * buffers + b + 1
                y[w, b, s, 100:103] = (n, 10 * n + s, 2.5)
                y[w, b, s, 350] = 4 * (s + 1)
    peaks = np.array([(b"[A]+", 2.28, 2.2, 2.4), (b"[B]+", 16.0, 15.5, 16.5)], dtype=[("label", "S64"), ("mass", "<f4"), ("lower integration limit", "<f4"), ("upper integration limit", "<f4")])
    with h5py.File(path, "w", userblock_size=512 if spectra == "rows" else 0) as f:
        # the numbers of the maker are lists of one
        def put(o, **v):
            for k, x in v.items():
                o.attrs[k.replace("_", " ")] = np.bytes_(x) if isinstance(x, str) else np.array([x])
        put(f, NbrBlocks=np.int32(blocks), NbrBufs=np.int32(buffers), NbrSegments=np.int32(segments), NbrWaveforms=np.int32(1000), NbrWrites=np.int32(writes), IonMode=ion,
            TofDAQ_Version=np.float32(1.5), Computer_ID="invented", Configuration_File_Contents="x" * 400)
        g = f.create_group("FullSpectra")
        put(g, MassCalibMode=np.int32(mode), MassCalibration_p1=p1, MassCalibration_p2=p2, MassCalibration_p3=p3)
        g.create_dataset("MassAxis", data=axis.astype("float32"))
        if spectra:
            g.create_dataset("SumSpectrum", data=y.sum(axis=(0, 1, 2), dtype="float64"))
        if spectra == "rows":
            g.create_dataset("TofData", data=y, chunks=(1, 2, max(1, segments - 1), 150), compression="gzip")
        g = f.create_group("PeakData")
        g.create_dataset("PeakTable", data=peaks)
        areas = np.stack([y[..., 95:110].sum(axis=-1), y[..., 340:360].sum(axis=-1)], axis=-1) / 1000
        g.create_dataset("PeakData", data=areas, chunks=(1, buffers, segments, 1), compression="gzip")
        g = f.create_group("TimingData")
        put(g, AcquisitionTimeZero=np.uint64(116444736000000000 + 1420167845 * 10**7), TofPeriod=np.int64(50000))
        t = 0.6 * np.arange(writes * buffers).reshape(writes, buffers)
        if last is not None:
            t[-1, last:] = 0
        g.create_dataset("BufTimes", data=t)
    if spectra == "rows":  # TofDaq starts its files with a text
        with open(path, "r+b") as f:
            f.write(b"=" * 511 + b"\n")


def iarc(path, gas, columns, scans):
    """The points of one gas in a `.iarc` of ionOS, invented numbers (docs/agenti/iarc.md): a row for each scan, each in a chunk of its own, the collectors in ampere and out of order."""
    names = ["Scan", "Beam1", "Beam2", "Beam4", "Beam3"]
    rows = np.zeros(scans, dtype=[(n, "<f8") for n in names])
    rows["Scan"] = np.arange(scans)
    for n in names[1:]:
        rows[n] = columns[int(n[4:]) - 1] * (1.0 + np.exp(-(((np.arange(scans) - scans / 2) / 3.0) ** 2)))
    with h5py.File(path, "w") as f:
        d = f.create_dataset("DataSet", data=rows, chunks=(1,), maxshape=(None,))
        d.attrs["Species"] = np.bytes_(gas)
        d.attrs["Tuning"] = np.bytes_(b" ")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    write(OUT / "synth.mzMLb", [5, 3, 8], chunk=4)
    write(OUT / "synth_contiguous.mzMLb", [5, 3, 8])
    write(OUT / "synth_bigendian.mzMLb", [5, 3, 8], mz_type=">f8")
    write(OUT / "synth_many_chunks.mzMLb", [3000, 2, 5], chunk=8)
    write(OUT / "synth_zstd.mzMLb", [5, 3, 8], chunk=4, zstd=True)
    with h5py.File(OUT / "not_mzmlb.h5", "w") as f:  # HDF5, but not an mzMLb file: no dataset `mzML`
        f.create_dataset("x", data=np.arange(4, dtype="int32"))
    mz5(OUT / "synth.mz5", [5, 0, 8])
    mz5(OUT / "synth_plain.mz5", [5, 3], delta=False)
    mbi(OUT / "synth.mbi", MBI_FRAMES)
    mbi(OUT / "synth_plain.mbi", MBI_FRAMES, plain=True)
    with h5py.File(OUT / "dense.h5", "w", track_order=True) as f:  # groups of many members and attributes, which HDF5 keeps in a heap
        for k in range(300):
            f.attrs[f"attribute {k}"] = f"value {k} " + "." * (k % 60)
        f.attrs["long"] = "ab" * 6000
        for k in range(20):
            f.create_group(f"group {k}", track_order=True)
        for k in range(1500):
            f["group 7"][f"link {k}"] = f["group 3"]
        f["group 7"].create_dataset("numbers", data=np.arange(5, dtype="int32"))
    tofwerk(OUT / "synth.h5", 2, last=2)
    tofwerk(OUT / "synth_segments.h5", 1, segments=4, mode=2)
    tofwerk(OUT / "synth_blocks.h5", 1, segments=4, blocks=5, mode=5, ion="negative")
    tofwerk(OUT / "synth_sum.h5", 1, spectra="sum")
    tofwerk(OUT / "synth_areas.h5", 2, segments=4, spectra="")
    iarc(OUT / "iarc_n2.h5", "N2", [2e-9, 1.5e-11, 1e-11, 1e-9], 24)
    iarc(OUT / "iarc_co2.h5", "CO2", [3e-9, 3.5e-11, 1.25e-11, 1e-9], 20)
    for p in sorted(q for e in ("mzMLb", "mz5", "mbi", "h5") for q in OUT.glob(f"*.{e}")):
        print(p.name, p.stat().st_size)
