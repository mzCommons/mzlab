"""Writes the invented run and the invented proteins of the peptide search (tests/data/pepsearch): `python3 tests/pepsearch_data.py`.

120 product-ion spectra with the b and y ions of tryptic peptides, computed here from the residue masses and not by the engine; in some a methionine is
oxidised, the charge is not said or the second isotope was selected. Then spectra of noise and scans that are not searched: a negative one and a wide window.
"""
import base64
import pathlib
import random
import struct
import zlib

HERE = pathlib.Path(__file__).parent / "data" / "pepsearch"
WATER, PROTON, C13 = 18.0105646863, 1.00727646688, 1.0033548378
MASS = {"G": 57.02146372, "A": 71.03711378, "S": 87.03202840, "P": 97.05276385, "V": 99.06841391, "T": 101.04767847, "C": 103.00918448,
        "L": 113.08406398, "N": 114.04292744, "D": 115.02694303, "Q": 128.05857751, "K": 128.09496302, "E": 129.04259309, "M": 131.04048461,
        "H": 137.05891186, "F": 147.06841391, "R": 156.10111103, "Y": 163.06332853, "W": 186.07931295}
FIXED = {"C": 57.02146372}
OXYGEN = 15.99491462


def cv(acc, name, value="", unit=""):
    return f'<cvParam cvRef="MS" accession="{acc}" name="{name}" value="{value}"{unit}/>'


def array(values, kind):
    wide = kind == "mz"
    raw = base64.b64encode(zlib.compress(struct.pack(f"<{len(values)}{'d' if wide else 'f'}", *values), 9)).decode()
    size = cv("MS:1000523", "64-bit float") if wide else cv("MS:1000521", "32-bit float")
    name = cv("MS:1000514", "m/z array") if kind == "mz" else cv("MS:1000515", "intensity array")
    return (f'<binaryDataArray encodedLength="{len(raw)}">{size}{cv("MS:1000574", "zlib compression")}{name}'
            f"<binary>{raw}</binary></binaryDataArray>")


def scan(i, level, points, precursor=None, charge=None, half=0.8, positive=True):
    points = sorted(points)
    head = cv("MS:1000511", "ms level", level) + cv("MS:1000127", "centroid spectrum")
    head += cv("MS:1000130", "positive scan") if positive else cv("MS:1000129", "negative scan")
    text = f"FTMS {'+' if positive else '-'} p NSI Full ms [300.00-1800.00]" if level == 1 else ""
    if precursor:
        text = f"FTMS {'+' if positive else '-'} c NSI d Full ms2 {precursor:.4f}@hcd28.00 [100.00-2000.00]"
    minute = ' unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"'
    head += (f'<scanList count="1">{cv("MS:1000795", "no combination")}<scan>{cv("MS:1000016", "scan start time", f"{i * 0.01:.2f}", minute)}'
             f'{cv("MS:1000512", "filter string", text)}</scan></scanList>')
    if precursor:
        ion = cv("MS:1000744", "selected ion m/z", f"{precursor:.6f}") + (cv("MS:1000041", "charge state", charge) if charge else "")
        window = (cv("MS:1000827", "isolation window target m/z", f"{precursor:.4f}") + cv("MS:1000828", "isolation window lower offset", half)
                  + cv("MS:1000829", "isolation window upper offset", half))
        head += (f'<precursorList count="1"><precursor><isolationWindow>{window}</isolationWindow><selectedIonList count="1"><selectedIon>{ion}'
                 f'</selectedIon></selectedIonList><activation>{cv("MS:1000422", "beam-type collision-induced dissociation")}</activation></precursor></precursorList>')
    arrays = array([p[0] for p in points], "mz") + array([p[1] for p in points], "y")
    return (f'<spectrum index="{i - 1}" id="controllerType=0 controllerNumber=1 scan={i}" defaultArrayLength="{len(points)}">{head}'
            f'<binaryDataArrayList count="2">{arrays}</binaryDataArrayList></spectrum>')


def tryptic(sequence):
    out, start = [], 0
    for i, aa in enumerate(sequence):
        if aa in "KR" and sequence[i + 1:i + 2] != "P":
            out.append(sequence[start:i + 1])
            start = i + 1
    return [p for p in out if 7 <= len(p) <= 24]


def ions(peptide, oxidised):
    masses = [MASS[a] + FIXED.get(a, 0) + (OXYGEN if i == oxidised else 0) for i, a in enumerate(peptide)]
    b = [sum(masses[:k]) + PROTON for k in range(1, len(masses))]
    y = [sum(masses[k:]) + WATER + PROTON for k in range(1, len(masses))]
    return sum(masses) + WATER, b, y


def document(spectra):
    """The mzML of these scans."""
    head = ('<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="2">'
            '<cv id="MS" fullName="PSI-MS" version="4.1.0" URI="https://purl.obolibrary.org/obo/ms.obo"/>'
            '<cv id="UO" fullName="Unit Ontology" URI="https://purl.obolibrary.org/obo/uo.obo"/></cvList>'
            f'<fileDescription><fileContent>{cv("MS:1000580", "MSn spectrum")}</fileContent></fileDescription>'
            f'<softwareList count="1"><software id="s" version="1">{cv("MS:1000799", "custom unreleased software tool", "invented")}</software></softwareList>'
            '<instrumentConfigurationList count="1"><instrumentConfiguration id="IC1">'
            f'{cv("MS:1000031", "instrument model")}</instrumentConfiguration></instrumentConfigurationList>'
            f'<dataProcessingList count="1"><dataProcessing id="d"><processingMethod order="0" softwareRef="s">{cv("MS:1000544", "Conversion to mzML")}'
            '</processingMethod></dataProcessing></dataProcessingList>'
            f'<run id="invented" defaultInstrumentConfigurationRef="IC1"><spectrumList count="{len(spectra)}" defaultDataProcessingRef="d">\n')
    return head + "\n".join(spectra) + "\n</spectrumList></run></mzML>\n"


def main():
    rng = random.Random(8901)
    letters = "AACDEEFGGHKLLLLMNPQRSSTTVVWY"
    proteins = [(f"INV{k + 1:02d}", "M" + "".join(rng.choice(letters) for _ in range(260))) for k in range(16)]
    peptides = sorted({p for _, s in proteins for p in tryptic(s)})
    rng.shuffle(peptides)
    spectra, i = [], 0

    def noise(n, top=1500):
        return [(round(rng.uniform(110, top), 2), rng.randint(1, 12)) for _ in range(n)]

    for k, peptide in enumerate(peptides[:120]):
        if k % 20 == 0:
            i += 1
            spectra.append(scan(i, 1, noise(20)))
        oxidised = peptide.find("M") if k % 3 == 0 else -1
        mass, b, y = ions(peptide, oxidised)
        z = 2 if len(peptide) < 16 else 3
        isotope = 1 if k % 17 == 5 else 0
        points = [(m * (1 + rng.uniform(-4e-6, 4e-6)), rng.randint(20, 60)) for m in b if m > 110 and rng.random() < 0.8]
        points += [(m * (1 + rng.uniform(-4e-6, 4e-6)), rng.randint(40, 100)) for m in y if m > 110 and rng.random() < 0.9]
        i += 1
        spectra.append(scan(i, 2, points + noise(12), (mass + isotope * C13) / z + PROTON, None if k % 11 == 3 else z))
    for _ in range(8):
        i += 1
        spectra.append(scan(i, 2, noise(30), rng.uniform(450, 900), 2))
    i += 1
    spectra.append(scan(i, 2, noise(30), 512.3, 2, positive=False))
    i += 1
    spectra.append(scan(i, 2, noise(30), 612.5, half=12.5))
    HERE.mkdir(parents=True, exist_ok=True)
    (HERE / "run.mzML").write_text(document(spectra), encoding="utf-8", newline="\n")
    fasta = "".join(f">{n} invented protein\n" + "".join(s[k:k + 60] + "\n" for k in range(0, len(s), 60)) for n, s in proteins)
    (HERE / "proteins.fasta").write_text(fasta + ">DECOY_INV01 left out\nMAAAKAAAR\n>INV99 damaged\nMAA1KAAAR\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
