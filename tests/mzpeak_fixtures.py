#!/usr/bin/env python3
"""Writes the small synthetic mzPeak 0.9 archives of crates/mzlab-lettori/tests/data/mzpeak with pyarrow (a Parquet writer that is not ours); every value is invented by formula.

Run it again only when a fixture has to change: `python3 tests/mzpeak_fixtures.py`. It needs `pyarrow`. The files are small and committed; the tests never run this script.
Files: synth_point.mzpeak (point layout, null marking), synth_chunked.mzpeak (chunk layout, delta and basic encodings), synth_future.mzpeak (a version this reader was not written for), synth_zstd.mzpeak (the chunk layout with zstd pages, the codec of the official examples),
synth_grid.mzpeak (the chunk layout with the coordinate grid encoding, plain chunks beside it),
synth_uv.mzpeak (the point archive with optical spectra: `wavelength_spectra_*`),
synth_mobility.mzpeak (the point archive with a drift time for each centroid, and one per scan and selected ion),
synth_aux.mzpeak (the point archive with auxiliary arrays: beside the peaks, in place of the columns, and some that cannot stand beside them),
synth_unpacked/ (the point archive as a folder). The Parquet encodings and codecs are in crates/mzlab-parquet/tests/data (the same script, `parquet` argument).
"""
import json
import struct
import sys
import zipfile
import zlib
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates/mzlab-lettori/tests/data/mzpeak"
OUT_PARQUET = ROOT / "crates/mzlab-parquet/tests/data"

# Four spectra. 0: MS1 profile with a null at each end (zero runs stripped); 1: MS2 centroids with a precursor; 2: MS1 centroids; 3: MS1 profile.
MZ0 = [99.9, 100.0, 100.1, 100.2, 100.3]
IN0 = [0.0, 10.0, 20.0, 10.0, 0.0]
PEAKS1 = ([150.25, 250.5, 350.75], [100.0, 300.0, 200.0])
PEAKS2 = ([120.5, 220.5, 320.5, 420.5], [5.0, 50.0, 25.0, 10.0])
MZ3 = [200.0, 200.5, 201.0, 201.5, 202.0]
IN3 = [1.0, 2.0, 3.0, 2.0, 1.0]

PARAM = pa.struct([("value", pa.struct([("integer", pa.int64()), ("float", pa.float64()), ("string", pa.large_string()), ("boolean", pa.bool_())])),
                   ("accession", pa.string()), ("name", pa.large_string()), ("unit", pa.string())])
PARAMS = pa.large_list(PARAM)


def entry(path, array_type, name, data_type, unit, fmt, transform, rank, context="spectrum"):
    return {"context": context, "path": path, "data_type": data_type, "array_type": array_type, "array_name": name, "unit": unit, "buffer_format": fmt,
            "transform": transform, "data_processing_id": None, "buffer_priority": "primary", "sorting_rank": rank}


def footer(prefix, entries, count, points, context="spectrum"):
    idx = json.dumps({"prefix": prefix, "entries": entries}, indent=2)
    return {f"{context}_array_index": idx, f"{context}_count": str(count), f"{context}_data_point_count": str(points)}


CODEC = "snappy"  # the codec of the archive being written (the site module reads snappy itself; zstd pages need the module `zstd`)


def write(path, table, kv=None, **kw):
    if kv:
        table = table.replace_schema_metadata({**(table.schema.metadata or {}), **{k: v for k, v in kv.items()}})
    pq.write_table(table, path, compression=CODEC, **kw)


def point_table(idx_name, rows, null_marked=()):
    """rows: list of (index, mz, intensity); the entries of `null_marked` are given with a null first and last point."""
    st = pa.struct([(idx_name, pa.uint64()), ("mz", pa.float64()), ("intensity", pa.float32())])
    vals = [{idx_name: i, "mz": m, "intensity": v} for i, m, v in rows]
    return pa.table({"point": pa.array(vals, type=st)})


def spectra_signal(root, null_marking):
    mz_tr, in_tr = ("MS:1003902", "MS:1003901") if null_marking else (None, None)
    entries = [entry("point.spectrum_index", "MS:1003870", "index array", "MS:1000522", None, "index", None, 0),
               entry("point.mz", "MS:1000514", "m/z array", "MS:1000523", "MS:1000040", "point", mz_tr, 1),
               entry("point.intensity", "MS:1000515", "intensity array", "MS:1000521", "MS:1000131", "point", in_tr, None)]
    return entries


def data_rows():
    # spectrum 0 keeps its two null points (a null m/z and a null intensity in the same row)
    rows = [(0, None if k in (0, 4) else m, None if k in (0, 4) else i) for k, (m, i) in enumerate(zip(MZ0, IN0))]
    rows += [(3, m, i) for m, i in zip(MZ3, IN3)]
    return rows


def peak_rows():
    return [(1, m, i) for m, i in zip(*PEAKS1)] + [(2, m, i) for m, i in zip(*PEAKS2)]


def spectra_metadata():
    ids = [f"scan={k + 1}" for k in range(4)]
    cols = {
        "index": pa.array(range(4), pa.uint64()),
        "id": pa.array(ids, pa.large_string()),
        "ms_level": pa.array([1, 2, 1, 1], pa.uint8()),
        "time": pa.array([0.1, 0.2, 0.3, 0.4], pa.float64()),
        "scan_polarity": pa.array([1, 1, 1, -1], pa.int8()),
        "spectrum_representation": pa.array(["MS:1000128", "MS:1000127", "MS:1000127", "MS:1000128"]),
        "spectrum_type": pa.array(["MS:1000579", "MS:1000580", "MS:1000579", "MS:1000579"]),
        "number_of_data_points": pa.array([5, None, None, 5], pa.uint64()),
        "number_of_peaks": pa.array([None, 3, 4, None], pa.uint64()),
        "polynomial_delta_coordinate_interpolation_parameters": pa.array([[0.0, 0.0, 0.0], None, None, None], pa.large_list(pa.float64())),
    }
    return pa.table(cols)


def scans():
    win = pa.struct([("scan_window_lower_limit", pa.float32()), ("scan_window_upper_limit", pa.float32()), ("parameters", PARAMS)])
    return pa.table({
        "source_index": pa.array(range(4), pa.uint64()),
        "scan_index": pa.array(range(4), pa.uint64()),
        "scan_start_time": pa.array([0.1, 0.2, 0.3, 0.4], pa.float64()),
        "filter_string": pa.array(["FTMS + p ESI Full ms [50.00-500.00]", "FTMS + p ESI d Full ms2 250.50@hcd30.00 [50.00-500.00]",
                                   "FTMS + p ESI Full ms [50.00-500.00]", "FTMS - p ESI Full ms [50.00-500.00]"], pa.large_string()),
        "ion_injection_time": pa.array([10.0, 20.0, 30.0, 40.0], pa.float32()),
        "scan_windows": pa.array([[{"scan_window_lower_limit": 50.0, "scan_window_upper_limit": 500.0, "parameters": []}]] * 4, pa.large_list(win)),
    })


def precursors():
    iso = pa.struct([("isolation_window_target", pa.float32()), ("isolation_window_lower_offset", pa.float32()), ("isolation_window_upper_offset", pa.float32()), ("parameters", PARAMS)])
    act = pa.struct([("dissociation_method", pa.string()), ("collision_energy", pa.float32()), ("parameters", PARAMS)])
    return pa.table({
        "source_index": pa.array([1], pa.uint64()),
        "precursor_index": pa.array([0], pa.uint64()),
        "precursor_id": pa.array(["scan=1"], pa.large_string()),
        "isolation_window": pa.array([{"isolation_window_target": 250.5, "isolation_window_lower_offset": 1.0, "isolation_window_upper_offset": 1.0, "parameters": []}], iso),
        "activation": pa.array([{"dissociation_method": "MS:1000422", "collision_energy": 30.0, "parameters": []}], act),
    })


def selected_ions():
    return pa.table({
        "source_index": pa.array([1], pa.uint64()),
        "precursor_index": pa.array([0], pa.uint64()),
        "selected_ion_index": pa.array([0], pa.uint64()),
        "selected_ion_mz": pa.array([250.5], pa.float64()),
        "charge_state": pa.array([2], pa.int32()),
        "peak_intensity": pa.array([1000.0], pa.float32()),
    })


def chrom_metadata():
    return pa.table({
        "index": pa.array([0], pa.uint64()),
        "id": pa.array(["TIC"], pa.large_string()),
        "scan_polarity": pa.array([0], pa.int8()),
        "chromatogram_type": pa.array(["MS:1000235"]),
        "number_of_data_points": pa.array([4], pa.uint64()),
    })


def chrom_data():
    st = pa.struct([("chromatogram_index", pa.uint64()), ("time", pa.float64()), ("intensity", pa.float32())])
    vals = [{"chromatogram_index": 0, "time": t, "intensity": v} for t, v in zip([0.1, 0.2, 0.3, 0.4], [30.0, 600.0, 110.0, 9.0])]
    return pa.table({"point": pa.array(vals, st)})


def chunk_table(chunks):
    """chunks: list of (spectrum_index, start, end, values(list, deltas or absolute), encoding, intensities)."""
    st = pa.struct([("spectrum_index", pa.uint64()), ("mz_chunk_start", pa.float64()), ("mz_chunk_end", pa.float64()), ("mz_chunk_values", pa.large_list(pa.float64())),
                    ("chunk_encoding", pa.string()), ("intensity", pa.large_list(pa.float32()))])
    vals = [{"spectrum_index": i, "mz_chunk_start": s, "mz_chunk_end": e, "mz_chunk_values": v, "chunk_encoding": enc, "intensity": inten} for i, s, e, v, enc, inten in chunks]
    return pa.table({"chunk": pa.array(vals, st)})


def chunk_entries():
    mz = lambda p, f: entry(p, "MS:1000514", "m/z array", "MS:1000523", "MS:1000040", f, "MS:1003902", 1)
    return [entry("chunk.spectrum_index", "MS:1003870", "index array", "MS:1000522", None, "index", None, 0),
            mz("chunk.mz_chunk_start", "chunk_start"), mz("chunk.mz_chunk_end", "chunk_end"), mz("chunk.mz_chunk_values", "chunk_values"), mz("chunk.chunk_encoding", "chunk_encoding"),
            entry("chunk.intensity", "MS:1000515", "intensity array", "MS:1000521", "MS:1000131", "chunk_secondary", "MS:1003901", None)]


def grid_chunk_table():
    """Spectrum 0 on a linear grid; the first chunk of spectrum 3 on the flight time grid of a timsTOF with its intensities on a linear grid, the second one plain."""
    grid = pa.struct([pa.field("grid_type", pa.large_string(), False), pa.field("parameters", pa.large_list(pa.float64()), False), pa.field("indices", pa.large_list(pa.uint32()), False)])
    st = pa.struct([("spectrum_index", pa.uint64()), ("mz_chunk_start", pa.float64()), ("mz_chunk_end", pa.float64()), ("mz_chunk_values", pa.large_list(pa.float64())),
                    ("chunk_encoding", pa.string()), ("intensity", pa.large_list(pa.float32())), ("mz_grid", grid), ("intensity_grid", grid)])
    b, a = 14.14, 1e-11  # a step so small that the indices need all of their 32 bits
    k = [round((m**0.5 - b) / a) for m in MZ3[:3]]
    rows = [(0, MZ0[0], MZ0[-1], None, "MS:1003826", IN0, {"grid_type": "MS:1003824", "parameters": [99.9, 0.1, 1.0], "indices": [0, 1, 1, 1, 1]}, None),
            (3, MZ3[0], MZ3[2], None, "MS:1003826", None, {"grid_type": "MS:9999002", "parameters": [0.0, 1.0, 0.0, 0.0, 0.0, a, b], "indices": [k[0], k[1] - k[0], k[2] - k[1]]},
             {"grid_type": "MS:1003824", "parameters": [0.0, 1.0], "indices": [1, 2, 3]}),
            (3, MZ3[3], MZ3[4], MZ3[4:], "MS:1000576", IN3[3:], None, None)]
    return pa.table({"chunk": pa.array([dict(zip(st.names, r)) for r in rows], st)})


def grid_entries():
    out = [{**e, "transform": None} for e in chunk_entries()]
    return out + [entry("chunk.mz_grid", "MS:1000514", "m/z array", "MS:1000523", "MS:1000040", "chunk_transform", "MS:1003826", 1),
                  entry("chunk.intensity_grid", "MS:1000515", "intensity array", "MS:1000521", "MS:1000131", "chunk_transform", "MS:1003826", None)]


# Five optical spectra of five wavelengths: a band at 260 nm that rises and falls, on a sloping baseline. The fourth is typed as absorption; the last has its time in the scan table only.
UV_NM = [240.0, 250.0, 260.0, 270.0, 280.0]
UV_T = [0.05, 0.15, 0.25, 0.35, 0.45]
UV_Y = [[round(h * b + 0.5 * k, 3) for k, b in enumerate((0.25, 0.5, 1.0, 0.5, 0.125))] for h in (0.0, 8.0, 40.0, 16.0, 4.0)]


def optical(tmp):
    """The members of the optical spectra; gives their rows of the index."""
    kind = "wavelength_spectrum"
    st = pa.struct([(f"{kind}_index", pa.uint64()), ("wavelength", pa.float32()), ("intensity", pa.float32())])
    rows = [{f"{kind}_index": k, "wavelength": w, "intensity": y} for k, ys in enumerate(UV_Y) for w, y in zip(UV_NM, ys)]
    ent = [entry(f"point.{kind}_index", "MS:1003870", "index array", "MS:1000522", None, "index", None, 0, kind),
           entry("point.wavelength", "MS:1000617", "wavelength array", "MS:1000521", "UO:0000018", "point", None, 1, kind),
           entry("point.intensity", "MS:1000515", "intensity array", "MS:1000521", "UO:0000269", "point", None, None, kind)]
    write(tmp / "wavelength_spectra_data.parquet", pa.table({"point": pa.array(rows, st)}), footer("point", ent, 5, 25, kind))
    write(tmp / "wavelength_spectra_metadata.parquet", pa.table({
        "index": pa.array(range(5), pa.uint64()),
        "id": pa.array([f"uv scan={k + 1}" for k in range(5)], pa.large_string()),
        "time": pa.array([*UV_T[:4], None], pa.float64()),
        "spectrum_type": pa.array(["MS:1000804"] * 3 + ["MS:1000806", "MS:1000804"]),
        "number_of_data_points": pa.array([5] * 5, pa.uint64())}))
    write(tmp / "wavelength_spectra_metadata_scans.parquet", pa.table({
        "source_index": pa.array(range(5), pa.uint64()), "scan_index": pa.array(range(5), pa.uint64()), "scan_start_time": pa.array(UV_T, pa.float64())}))
    names = [("data", "data_arrays"), ("metadata", "metadata"), ("metadata_scans", "scans")]
    return [{"name": f"wavelength_spectra_{n}.parquet", "entity_type": kind, "data_kind": k, "parameters": [], "column_mapping": []} for n, k in names]


# The centroids of spectra 1 and 2 with the drift time of each point: spectrum 1 by m/z (two points of one m/z), spectrum 2 in the order of the ramp.
MOB1 = ([150.25, 250.5, 250.5, 350.75], [100.0, 200.0, 100.0, 200.0], [1.5, 2.0, 2.5, 3.0])
MOB2 = ([220.5, 420.5, 120.5, 320.5, 220.5], [20.0, 10.0, 5.0, 25.0, 30.0], [1.0, 1.0, 1.5, 1.5, 2.0])
SCAN_MOB = [None, 2.25, None, 4.5]


def mobility(tmp):
    """The peaks, the scans and the selected ion of the archive again, with their ion mobility."""
    st = pa.struct([("spectrum_index", pa.uint64()), ("mz", pa.float64()), ("intensity", pa.float32()), ("drift", pa.float32())])
    rows = [dict(zip(st.names, (i, *p))) for i, m in ((1, MOB1), (2, MOB2)) for p in zip(*m)]
    ent = spectra_signal(tmp, False) + [entry("point.drift", "MS:1002477", "mean ion mobility drift time array", "MS:1000521", "UO:0000028", "point", None, None)]
    write(tmp / "spectra_peaks.parquet", pa.table({"point": pa.array(rows, st)}), footer("point", ent, 2, 9))
    for name, table, value in (("scans", scans(), SCAN_MOB), ("selected_ions", selected_ions(), [2.25])):
        kind = ["MS:1002476" if v else None for v in value]
        table = table.append_column("ion_mobility_value", pa.array(value, pa.float64())).append_column("ion_mobility_type", pa.array(kind, pa.string()))
        write(tmp / f"spectra_metadata_{name}.parquet", table)


AUX = pa.large_list(pa.struct([
    pa.field("data", pa.large_list(pa.uint8()), False), pa.field("name", PARAM, False), pa.field("data_type", pa.string(), False), pa.field("compression", pa.string(), False),
    pa.field("items", pa.int64(), False), ("unit", pa.string()), ("parameters", PARAMS), ("data_processing_id", pa.string())]))


def aux(term, name, values, kind="d", unit=None, packed=False, value=None):
    """One auxiliary array of the numbers `values` (`kind` as in `struct`), or of a text."""
    raw = values.encode() if kind == "s" else struct.pack(f"<{len(values)}{kind}", *values)
    text = value and {"integer": None, "float": None, "string": value, "boolean": None}
    return {"data": list(zlib.compress(raw) if packed else raw), "name": {"value": text, "accession": term, "name": name, "unit": None},
            "data_type": {"d": "MS:1000523", "f": "MS:1000521", "i": "MS:1000519", "s": "MS:1001479"}[kind], "compression": "MS:1000574" if packed else "MS:1000576",
            "items": len(values), "unit": unit, "parameters": None, "data_processing_id": None}


def auxiliary(tmp):
    """The tables of the archive again, with auxiliary arrays: spectrum 2 and the second chromatogram have no other arrays."""
    beside = [aux("MS:1000516", "charge array", [1, 2, 1], "i"), aux("MS:1000517", "signal to noise array", [8.5, 32.0, 16.25], "f", packed=True),
              aux("MS:1000786", "non-standard data array", [0.5, 0.25, 0.125], value="baseline"), aux("MS:1003143", "mass array", [149.25, 249.5, 349.75], unit="UO:0000221"),
              aux("MS:1000820", "flow rate array", [0.5, 0.75]), aux(None, "comments", "abc", "s"), aux("MS:1000515", "intensity array", [1.0, 2.0, 3.0])]
    alone = [aux("MS:1000514", "m/z array", PEAKS2[0], unit="MS:1000040", packed=True), aux("MS:1000515", "intensity array", PEAKS2[1], "f", unit="MS:1000131")]
    write(tmp / "spectra_peaks.parquet", point_table("spectrum_index", [r for r in peak_rows() if r[0] == 1]), footer("point", spectra_signal(tmp, False), 1, 3))
    meta = spectra_metadata()
    meta = meta.set_column(meta.schema.get_field_index("number_of_peaks"), "number_of_peaks", pa.array([None, 3, None, None], pa.uint64()))
    write(tmp / "spectra_metadata.parquet", meta.append_column("auxiliary_arrays", pa.array([None, beside, alone, []], AUX)))
    first = chrom_metadata().to_pylist()[0]
    pump = {**first, "index": 1, "id": "pump", "chromatogram_type": "MS:1003019", "number_of_data_points": None}
    meta = pa.Table.from_pylist([first, pump], chrom_metadata().schema)
    trace = [aux("MS:1000595", "time array", [0.0, 0.5, 1.0], unit="UO:0000031"), aux("MS:1000821", "pressure array", [100.0, 150.0, 125.0], "f", unit="UO:0000110")]
    write(tmp / "chromatograms_metadata.parquet", meta.append_column("auxiliary_arrays", pa.array([None, trace], AUX)))


def delta(v):
    return [round(b - a, 9) for a, b in zip(v, v[1:])]


def index_json(version, chunked):
    files = [("spectra_data.parquet", "spectrum", "data_arrays"), ("spectra_peaks.parquet", "spectrum", "peaks"), ("spectra_metadata.parquet", "spectrum", "metadata"),
             ("spectra_metadata_scans.parquet", "spectrum", "scans"), ("spectra_metadata_precursors.parquet", "spectrum", "precursors"),
             ("spectra_metadata_selected_ions.parquet", "spectrum", "selected_ions"), ("chromatograms_metadata.parquet", "chromatogram", "metadata"),
             ("chromatograms_data.parquet", "chromatogram", "data_arrays")]
    cols = {"spectra_metadata.parquet": [("ms level", "ms_level", "MS:1000511", None), ("number of data points", "number_of_data_points", "MS:1003060", None),
                                         ("number of peaks", "number_of_peaks", "MS:1003059", None),
                                         ("polynomial delta coordinate interpolation parameters", "polynomial_delta_coordinate_interpolation_parameters", "MS:1003821", None)],
            "spectra_metadata_scans.parquet": [("scan start time", "scan_start_time", "MS:1000016", "UO:0000031"), ("filter string", "filter_string", "MS:1000512", None),
                                               ("ion injection time", "ion_injection_time", "MS:1000927", "UO:0000028")]}
    return {"files": [{"name": n, "entity_type": e, "data_kind": k, "parameters": [],
                       "column_mapping": [{"name": a, "path": b, "accession": c, "unit": d} for a, b, c, d in cols.get(n, [])]} for n, e, k in files],
            "metadata": {"version": version, "cv_list": [{"id": "MS", "full_name": "Proteomics Standards Initiative Mass Spectrometry Ontology", "version": "4.1.0", "uri": "https://example.org/ms.obo"}],
                         "run": {"id": "synthetic_run", "start_time": "2026-01-01T00:00:00Z", "parameters": []},
                         "file_description": {"contents": [{"accession": "MS:1000579", "name": "MS1 spectrum", "value": None}], "source_files": []},
                         "sample_list": [], "software_list": [{"id": "synth", "version": "1", "parameters": [{"accession": "MS:1000531", "name": "software", "value": None}]}],
                         "instrument_configuration_list": [], "data_processing_method_list": [], "scan_settings_list": []}}


def members(version, chunked, tmp, grid=False, uv=False, more=None):
    peaks = point_table("spectrum_index", peak_rows())
    peak_entries = spectra_signal(tmp, False)
    write(tmp / "spectra_peaks.parquet", peaks, footer("point", peak_entries, 2, 7))
    if grid:
        write(tmp / "spectra_data.parquet", grid_chunk_table(), footer("chunk", grid_entries(), 2, 10))
    elif chunked:
        # spectrum 0: one delta chunk that starts on the first (null-marked) point; spectrum 3: two chunks, one delta and one basic
        chunks = [(0, MZ0[0], MZ0[-1], delta(MZ0), "MS:1003089", IN0),
                  (3, MZ3[0], MZ3[2], delta(MZ3[:3]), "MS:1003089", IN3[:3]),
                  (3, MZ3[3], MZ3[4], MZ3[4:], "MS:1000576", IN3[3:])]
        write(tmp / "spectra_data.parquet", chunk_table(chunks), footer("chunk", chunk_entries(), 2, 10))
    else:
        write(tmp / "spectra_data.parquet", point_table("spectrum_index", data_rows()), footer("point", spectra_signal(tmp, True), 2, 10))
    write(tmp / "spectra_metadata.parquet", spectra_metadata())
    write(tmp / "spectra_metadata_scans.parquet", scans())
    write(tmp / "spectra_metadata_precursors.parquet", precursors())
    write(tmp / "spectra_metadata_selected_ions.parquet", selected_ions())
    write(tmp / "chromatograms_metadata.parquet", chrom_metadata())
    ce = [entry("point.chromatogram_index", "MS:1003870", "index array", "MS:1000522", None, "index", None, 0, "chromatogram"),
          entry("point.time", "MS:1000595", "time array", "MS:1000523", "UO:0000031", "point", None, 1, "chromatogram"),
          entry("point.intensity", "MS:1000515", "intensity array", "MS:1000521", "MS:1000131", "point", None, None, "chromatogram")]
    write(tmp / "chromatograms_data.parquet", chrom_data(), footer("point", ce, 1, 4, "chromatogram"))
    if more:
        more(tmp)
    index = index_json(version, chunked)
    if uv:
        index["files"] += optical(tmp)
    (tmp / "mzpeak_index.json").write_text(json.dumps(index, indent=1))


def build_zip(name, version, chunked, codec="snappy", grid=False, uv=False, more=None):
    import tempfile
    global CODEC
    CODEC = codec
    with tempfile.TemporaryDirectory() as d:
        tmp = Path(d)
        members(version, chunked, tmp, grid, uv, more)
        with zipfile.ZipFile(OUT / name, "w", zipfile.ZIP_STORED) as z:
            for p in sorted(tmp.iterdir()):
                z.write(p, p.name)


def build_dir(name):
    d = OUT / name
    d.mkdir(exist_ok=True)
    members("0.9.0", False, d)


def parquet_samples():
    """Small Parquet files that use each encoding and codec the reader carries: one column of 1000 integers and one of 1000 doubles, values by formula."""
    OUT_PARQUET.mkdir(parents=True, exist_ok=True)
    n = 1000
    ints = [(k * 37) % 1000 - 500 for k in range(n)]
    dbl = [100.0 + 0.125 * k for k in range(n)]
    txt = [f"row-{k % 17}-{k // 17}" for k in range(n)]
    nul = [None if k % 7 == 0 else k for k in range(n)]
    t = pa.table({"i": pa.array(ints, pa.int64()), "x": pa.array(dbl, pa.float64()), "s": pa.array(txt, pa.string()), "n": pa.array(nul, pa.int32()),
                  "l": pa.array([[k, k + 1] if k % 5 else [] for k in range(n)], pa.list_(pa.int32()))})
    for codec in ("none", "snappy", "gzip", "zstd", "lz4"):
        pq.write_table(t, OUT_PARQUET / f"plain_{codec}.parquet", compression=codec, use_dictionary=False, row_group_size=400)
    pq.write_table(t, OUT_PARQUET / "dictionary.parquet", compression="snappy", use_dictionary=True, row_group_size=400)
    pq.write_table(t, OUT_PARQUET / "page_v2.parquet", compression="zstd", data_page_version="2.0", use_dictionary=False, row_group_size=400)
    pq.write_table(t.select(["i", "n"]), OUT_PARQUET / "delta_binary.parquet", compression="none", use_dictionary=False,
                   column_encoding={"i": "DELTA_BINARY_PACKED", "n": "DELTA_BINARY_PACKED"}, row_group_size=400)
    pq.write_table(t.select(["s"]), OUT_PARQUET / "delta_bytes.parquet", compression="none", use_dictionary=False, column_encoding={"s": "DELTA_BYTE_ARRAY"})
    pq.write_table(t.select(["s"]), OUT_PARQUET / "delta_length.parquet", compression="none", use_dictionary=False, column_encoding={"s": "DELTA_LENGTH_BYTE_ARRAY"})
    pq.write_table(t.select(["x"]), OUT_PARQUET / "stream_split.parquet", compression="none", use_dictionary=False, column_encoding={"x": "BYTE_STREAM_SPLIT"})


def main():
    if "parquet" in sys.argv[1:]:
        parquet_samples()
        return
    OUT.mkdir(parents=True, exist_ok=True)
    build_zip("synth_point.mzpeak", "0.9.0", False)
    build_zip("synth_chunked.mzpeak", "0.9.0", True)
    build_zip("synth_future.mzpeak", "7.3.0", False)
    build_zip("synth_zstd.mzpeak", "0.9.0", True, "zstd")
    build_zip("synth_grid.mzpeak", "0.9.0", True, grid=True)
    build_zip("synth_uv.mzpeak", "0.9.0", False, uv=True)
    build_zip("synth_mobility.mzpeak", "0.9.0", False, more=mobility)
    build_zip("synth_aux.mzpeak", "0.9.0", False, more=auxiliary)
    build_dir("synth_unpacked")
    for p in sorted(OUT.rglob("*")):
        if p.is_file():
            print(p.relative_to(ROOT), p.stat().st_size)


if __name__ == "__main__":
    main()
