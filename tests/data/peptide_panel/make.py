"""Writes the files of this folder: an invented peptide (AGLTSVEK, light and labelled on K) in three SRM runs, one of them a sample, and in one PRM run.
Run `python3 tests/data/peptide_panel/make.py` after a change here; the files are in git because the Rust, the .wasm and the app tests read them."""
import base64
import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).parent
PROTON, WATER, LABEL = 1.007276466621, 18.0105646837, 8.0141988132
MASS = {"A": 71.03711378515, "G": 57.02146372069, "L": 113.08406397853, "T": 101.04767846918, "S": 87.03202840472, "V": 99.06841391407,
        "E": 129.04259308875, "K": 128.09496301519}
SEQ = "AGLTSVEK"
IONS = (4, 5, 6)
SHARE = (500.0, 1000.0, 250.0)
STEP = 0.01


def ion(n: int, label: float) -> float:
    return sum(MASS[a] for a in SEQ[-n:]) + WATER + label + PROTON


def precursor(label: float) -> float:
    return (sum(MASS[a] for a in SEQ) + WATER + label) / 2 + PROTON


def noise(i: int, seed: int) -> float:
    """Between -1 and 1, the same at every run."""
    return zlib.crc32(f"{seed}:{i}".encode()) / 0x7FFFFFFF - 1.0


def signal(t: float, i: int, height: float, seed: int) -> float:
    return round(20 + 2 * noise(i, seed) + height * math.exp(-0.5 * ((t - 10.1) / 0.04) ** 2), 3)


def array(kind: str, values: list) -> str:
    text = base64.b64encode(zlib.compress(struct.pack(f"<{len(values)}d", *values), 9)).decode()
    unit = ' unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"' if kind == "1000595" else ""
    name = {"1000595": "time array", "1000515": "intensity array", "1000514": "m/z array"}[kind]
    return (f'<binaryDataArray encodedLength="{len(text)}"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/>'
            f'<cvParam cvRef="MS" accession="MS:1000574" name="zlib compression"/><cvParam cvRef="MS" accession="MS:{kind}" name="{name}"{unit}/>'
            f"<binary>{text}</binary></binaryDataArray>")


def write(name: str, body: str) -> None:
    head = '<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="invented">\n'
    (HERE / name).write_text(f"{head}{body}</run></mzML>\n", encoding="utf-8")


def srm(name: str, light: float) -> None:
    """`light` is the light version over the labelled one."""
    time = [round(9.5 + STEP * i, 4) for i in range(121)]
    rows = []
    for label, part in ((0.0, light), (LABEL, 1.0)):
        for n, share in zip(IONS, SHARE):
            y = [signal(t, i, share * part, len(rows) + 1) for i, t in enumerate(time)]
            q1, q3 = precursor(label), ion(n, label)
            rows.append(
                f'<chromatogram index="{len(rows)}" id="SRM SIC Q1={q1:.4f} Q3={q3:.4f} sample=1" defaultArrayLength="{len(time)}">'
                '<cvParam cvRef="MS" accession="MS:1001473" name="selected reaction monitoring chromatogram"/>'
                f'<binaryDataArrayList count="2">{array("1000595", time)}{array("1000515", y)}</binaryDataArrayList></chromatogram>\n')
    write(name, f'<chromatogramList count="{len(rows)}">\n{"".join(rows)}</chromatogramList>')


def prm(name: str, light: float) -> None:
    rows = []
    for i in range(31):
        t = round(9.8 + 2 * STEP * i, 4)
        for label, part in ((0.0, light), (LABEL, 1.0)):
            mz = [round(ion(n, label), 5) for n in IONS]
            y = [signal(t, i, s * part, k + 1) for k, s in enumerate(SHARE)]
            at = precursor(label)
            rows.append(
                f'<spectrum index="{len(rows)}" id="scan={len(rows) + 1}" defaultArrayLength="3"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="2"/>'
                '<cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>'
                f'<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{t}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>'
                f'<precursorList count="1"><precursor><isolationWindow><cvParam cvRef="MS" accession="MS:1000827" name="isolation window target m/z" value="{at:.4f}"/>'
                '<cvParam cvRef="MS" accession="MS:1000828" name="isolation window lower offset" value="0.7"/><cvParam cvRef="MS" accession="MS:1000829" name="isolation window upper offset" value="0.7"/></isolationWindow>'
                f'<selectedIonList count="1"><selectedIon><cvParam cvRef="MS" accession="MS:1000744" name="selected ion m/z" value="{at:.4f}"/></selectedIon></selectedIonList>'
                '<activation><cvParam cvRef="MS" accession="MS:1000422" name="beam-type collision-induced dissociation"/></activation></precursor></precursorList>'
                f'<binaryDataArrayList count="2">{array("1000514", mz)}{array("1000515", y)}</binaryDataArrayList></spectrum>\n')
    write(name, f'<spectrumList count="{len(rows)}">\n{"".join(rows)}</spectrumList>')


def main() -> None:
    srm("level-10.mzML", 0.5)
    srm("level-40.mzML", 2.0)
    srm("sample.mzML", 1.0)
    prm("prm.mzML", 1.0)
    rows = [f"{SEQ[:-1]}K{tag},2,y{n},10.1,0.5,{amount}" for tag, amount in (("", ""), ("[Label:13C(6)15N(2)]", "50")) for n in IONS]
    (HERE / "list.csv").write_text("\n".join(["peptide,charge,ion,rt,window,amount", *rows]) + "\n", encoding="utf-8")
    (HERE / "standards.csv").write_text("file,amount\nlevel-10.mzML,10\nlevel-40.mzML,40\n", encoding="utf-8")


if __name__ == "__main__":
    main()
