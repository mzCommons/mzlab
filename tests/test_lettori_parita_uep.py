"""The reader of the `.uep` packages of Waters UNIFI: the module of the site and the CLI write the same mzML of two invented packages, whole and cut (docs/agenti/waters-uep.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, code", [("one.uep", 0), ("cut.uep", 3)])
def test_a_unifi_package_equals_cli(tools, name, code):
    base = tools["tmp"] / "in_uep"
    synthetic(base)
    ds = base / f"synthetic/uep/{name}"
    cli = da_cli(tools, "uep_" + name.replace(".", "_"), ds, code=code)
    wasm = da_wasm(tools, "waters-uep", ds)
    assert (cli.count(b"<spectrum "), cli.count(b"<chromatogram ")) == (8, 4)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
