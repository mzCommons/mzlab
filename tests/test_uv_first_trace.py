"""The browser engine and CLI keep both named UV channels on an invented run."""
import json

from cargo_util import cli
from test_canali_wasm import ds, wasm_channels, work  # noqa: F401


def two_wavelengths(path):
    kind = '<cvParam cvRef="MS" accession="MS:1000813" name="absorption chromatogram" value=""/>'
    traces = "".join(ds._chrom(i, f"UV {nm} nm", [0., 1.], y, kind, "mAU")
                     for i, (nm, y) in enumerate([(254, [10., 20.]), (280, [30., 40.])]))
    path.write_text(f'<mzML><run id="uv"><chromatogramList count="2">{traces}</chromatogramList></run></mzML>',
                    encoding="utf-8")


def test_two_wavelengths_without_matrix(work):
    path = work / "two.mzML"
    two_wavelengths(path)
    actual = wasm_channels(work, path)
    assert actual.strip() == cli("file", "channels", str(path)).stdout.strip()
    channels = json.loads(actual)["channels"]
    assert [(c["id"], c["label"], c["family"], c["has_spectra"]) for c in channels] == [
        ("an:0", "UV 254 nm (mAU)", "uv", False),
        ("an:1", "UV 280 nm (mAU)", "uv", False),
    ]
