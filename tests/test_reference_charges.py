"""Synthetic selected-ion charge checks in the vendor-reference harness."""
import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1] / "tools"
sys.path.insert(0, str(TOOLS))
import external_reference as ref  # noqa: E402

TOL = json.loads(ref.MANIFEST.read_text())["tolerances"]


def _spectra(path, precursors):
    root = ET.Element("mzML")
    spectrum = ET.SubElement(root, "spectrum", id="scan=1")
    parents = ET.SubElement(spectrum, "precursorList", count=str(len(precursors)))
    for charges in precursors:
        ions = ET.SubElement(ET.SubElement(parents, "precursor"), "selectedIonList", count=str(len(charges)))
        for charge in charges:
            ion = ET.SubElement(ions, "selectedIon")
            if charge is not None:
                ET.SubElement(ion, "cvParam", accession="MS:1000041", value=str(charge))
    ET.ElementTree(root).write(path)
    return ref.read_mzml(path)["spectra"]


@pytest.mark.parametrize("mine, reference, checked, differences", [
    ([[2, 1]], [[2, 1]], 2, []),
    ([[2, None, 1]], [[2, None, 1]], 2, []),
    ([[3, 1]], [[2, 1]], 2, [(0, 0)]),
    ([[2, 3]], [[2, 1]], 2, [(0, 1)]),
    ([[None, 1]], [[2, 1]], 2, [(0, 0)]),
    ([[2, None]], [[2, 1]], 2, [(0, 1)]),
    ([[2]], [[2, 1]], 2, [(0, 1)]),
    ([[3, 1]], [[None, 1]], 1, []),
    ([[2, None, 1]], [[2, 1, None]], 2, [(0, 1)]),
    ([[2, 1], [3, 4]], [[3, 1], [3, 2]], 4, [(0, 0), (1, 1)]),
    ([[2]], [[None]], 0, []),
    ([[2]], [[2]], 1, []),
    ([[None]], [[2]], 1, [(0, 0)]),
])
def test_charge_per_reference_ion(tmp_path, mine, reference, checked, differences):
    actual = _spectra(tmp_path / "mine.mzML", mine)
    expected = _spectra(tmp_path / "reference.mzML", reference)
    result = ref.Result()
    ref.compare_spectra(actual, expected, TOL, result, arrays=False)
    assert result.n.get("charge", 0) == checked
    assert result.bad == ({"charge": len(differences)} if differences else {})
    for parent, ion in differences:
        assert any(f"precursor {parent} ion {ion}:" in text for text in result.ex["charge"])


def test_single_ion_scalar_is_compatible(tmp_path):
    spectra = _spectra(tmp_path / "single.mzML", [[2]])
    assert spectra[0]["precursors"][0]["charge"] == 2
