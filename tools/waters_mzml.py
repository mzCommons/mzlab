"""Synthetic mzML of a Waters file as msconvert writes it, all peaks invented: function 1 is the survey, function 2 full-range MS2 scans that the file does not
say are a lock mass (the Python twin of `crates/mzlab-core/src/scantable/waters_fixture.rs`).
    python3 tools/waters_mzml.py <out.mzML> [--reference | --ms1]
`--reference`: function 2 always has the same tallest ion, so mzLab reads it as a lock mass; without it the scans are the MS2 of the sample.
`--ms1`: function 2 is the MS2 of the sample, one scan for each survey, and function 3 the lock mass, which msconvert writes as MS1."""

import base64
import struct
import sys
from pathlib import Path

HEAD = (
    '<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><instrumentConfigurationList count="1">'
    '<instrumentConfiguration id="IC1"><cvParam cvRef="MS" accession="MS:1000126" name="Waters instrument model" value=""/><componentList count="1"><analyzer order="1">'
    '<cvParam cvRef="MS" accession="MS:1000084" name="time-of-flight" value=""/></analyzer></componentList></instrumentConfiguration></instrumentConfigurationList>'
)
PRECURSOR = (
    '<precursorList count="1"><precursor><isolationWindow><cvParam cvRef="MS" accession="MS:1000827" name="isolation window target m/z" value="400"/>'
    '<cvParam cvRef="MS" accession="MS:1000828" name="isolation window lower offset" value="350"/><cvParam cvRef="MS" accession="MS:1000829" name="isolation window upper offset" value="350"/>'
    '</isolationWindow><activation><cvParam cvRef="MS" accession="MS:1000045" name="collision energy" value="6"/></activation></precursor></precursorList>'
)


def cv(accession: str, name: str, value="") -> str:
    return f'<cvParam cvRef="MS" accession="{accession}" name="{name}" value="{value}"/>'


def array(values, accession: str, name: str) -> str:
    text = base64.b64encode(struct.pack(f"<{len(values)}d", *values)).decode()
    return (f'<binaryDataArray encodedLength="{len(text)}">{cv("MS:1000523", "64-bit float")}{cv("MS:1000576", "no compression")}{cv(accession, name)}'
            f"<binary>{text}</binary></binaryDataArray>")


def spectrum(index: int, function: int, scan: int, minutes: float, reference: bool) -> str:
    mz = [100.0 + 7.013 * c + 0.013 * k + 1e-4 * (scan % 5) for c in range(60) for k in range(3)]
    top = 7 * scan % 60 if function == 2 and not reference else 40
    y = [1000.0 + i * 37 % 500 + (9000.0 if i == 3 * top else 0.0) for i in range(len(mz))]
    time = f'<cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{minutes:.4f}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>'
    window = f'{cv("MS:1000501", "scan window lower limit", 50)}{cv("MS:1000500", "scan window upper limit", 750)}'
    return (f'<spectrum index="{index}" id="function={function} process=0 scan={scan}" defaultArrayLength="{len(mz)}">{cv("MS:1000511", "ms level", 2 if function == 2 else 1)}'
            f'{cv("MS:1000130", "positive scan")}{cv("MS:1000127", "centroid spectrum")}{cv("MS:1000285", "total ion current", 100000 + 1000 * (scan % 7))}'
            f'<scanList count="1"><scan>{time}<scanWindowList count="1"><scanWindow>{window}</scanWindow></scanWindowList></scan></scanList>{PRECURSOR if function == 2 else ""}'
            f'<binaryDataArrayList count="2">{array(mz, "MS:1000514", "m/z array")}{array(y, "MS:1000515", "intensity array")}</binaryDataArrayList></spectrum>\n')


def text(reference: bool, surveys: int = 200, every: int = 20) -> str:
    rows = [spectrum(i, 1, i + 1, 0.01 * i, reference) for i in range(surveys)]
    rows += [spectrum(surveys + k, 2, k + 1, 0.01 * i + 0.005, reference) for k, i in enumerate(range(0, surveys, every))]
    return f'{HEAD}<run id="r" defaultInstrumentConfigurationRef="IC1"><spectrumList count="{len(rows)}">\n{"".join(rows)}</spectrumList></run></mzML>\n'


def text_ms1(surveys: int = 300, every: int = 20) -> str:
    """Functions 1 and 2 take turns; function 3, the lock mass, runs once every `every` turns."""
    rows: list[str] = []
    for i in range(surveys):
        rows += [spectrum(len(rows) + f - 1, f, i + 1, 0.01 * i + 0.002 * f, False) for f in (1, 2)]
        if i % every == 0:
            rows.append(spectrum(len(rows), 3, i // every + 1, 0.01 * i + 0.008, True))
    return f'{HEAD}<run id="r" defaultInstrumentConfigurationRef="IC1"><spectrumList count="{len(rows)}">\n{"".join(rows)}</spectrumList></run></mzML>\n'


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(text_ms1() if "--ms1" in sys.argv else text("--reference" in sys.argv), encoding="utf-8")
