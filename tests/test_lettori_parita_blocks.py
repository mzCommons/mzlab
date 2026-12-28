"""Exercise multiple full sink blocks and the final partial block."""
from test_lettori_parita import da_cli, da_wasm, mzxml, tools  # noqa: F401


def test_mzml_sink_blocks(tools):
    source = mzxml(tools["tmp"] / "blocks.mzXML", n=1000)
    output = da_wasm(tools, "aperti", source)
    assert len(output) > 2 * 1024 * 1024
    assert output == da_cli(tools, "blocks", source)
