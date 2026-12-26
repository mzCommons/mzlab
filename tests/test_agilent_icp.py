"""An Agilent ICP-MS run on both faces: the CLI and the readers module of the site write the same mzML, a trace per element in counts per second."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, tools  # noqa: F401 (tools: the fixture)


@pytest.mark.parametrize("pairs,trace", [(False, b"SIM SIC Q1=75 dwell=100 polarity=positive name=As"), (True, b"SRM SIC Q1=75 Q3=91 dwell=100 polarity=positive name=As")])
def test_an_icp_ms_run_is_the_same_on_both_faces(tools, pairs, trace):
    import agilent_sintetico
    ds = agilent_sintetico.write_icp(tools["tmp"] / f"in_icp_{pairs}", pairs=pairs)
    cli = da_cli(tools, "agilent", ds)
    assert trace in cli and cli.count(b"<chromatogram ") == 5 and b"<spectrum " not in cli
    assert cli.count(b'unitAccession="MS:1000814" unitName="counts per second"') == 5
    wasm = da_wasm(tools, "agilent", ds)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
