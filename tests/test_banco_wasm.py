"""Compile the optional Thermo path even when the manual benchmark has no RAW input."""
from pathlib import Path
import subprocess


def test_benchmark_builds_with_thermo():
    bench = Path(__file__).resolve().parents[1] / "tools" / "banco_wasm"
    subprocess.run(
        ["cargo", "check", "--locked", "--target", "wasm32-unknown-unknown",
         "--features", "zlibrs,thermo"],
        cwd=bench, check=True,
    )
