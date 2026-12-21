# Architecture decisions

| Record | Question |
|---|---|
| [001 · Engine parity and units](001-engine-parity.md) | Where is a retention time converted? |
| [002 · Local storage and network](002-local-storage.md) | What persists and what can leave the device? |
| [003 · Replaying a result](003-replay.md) | What does an identical report establish? |

These records explain engineering choices. [AGENTS.md](../../AGENTS.md) remains the source of project rules. To change a decision, add a numbered record with the reason, affected contracts and replacement checks. Link it from the old record as its successor.

## Trace a reader in a clean public clone

Use the repository root in a POSIX shell. This exercise needs no laboratory files or credentials. Start with Git and Python 3.11. Record the revision so a second person can repeat the exercise.

```sh
git clone https://github.com/mzCommons/mzlab.git
cd mzlab
git rev-parse HEAD
python3 - <<'PY'
from pathlib import Path
from tempfile import TemporaryDirectory
from tests_e2e.formati_aperti import cdf_file

with TemporaryDirectory() as folder:
    path = Path(folder) / "example.cdf"
    tic = cdf_file(path, n=3)
    assert path.read_bytes()[:4] == b"CDF\x01" and len(tic) == 3
    print("Three synthetic ANDI-MS scans")
PY
```

This checks the [fixture writer](../../tests_e2e/formati_aperti.py) only. It writes one scan every three seconds. Predict the three times in minutes before opening the reader.

1. Find the extension in [the browser family table](../../mzlab/web/lettori-famiglie.js). The [module loader](../../mzlab/web/lettori-modulo.js) uses a [worker](../../mzlab/web/lettori-worker.js) to load the ANDI family on demand.
2. Follow `ENTRY_ANDI` in the [Rust registry](../../crates/mzlab-lettori/src/lib.rs) to [the reader](../../crates/mzlab-lettori/src/andi/ms.rs). Find the division by 60 when building the index. The expected times are 0, 0.05 and 0.10 minutes. Check what happens if the acquisition time column is missing.
3. Follow `file convert` from the [CLI catalog](../../crates/mzlab-cli/src/cmd/file.rs) to [conversion](../../crates/mzlab-cli/src/convert.rs). The [parity test](../../tests/test_lettori_parita.py) passes its own [synthetic ANDI input](../../crates/mzlab-lettori/examples/synthetic.rs) through both the CLI and the WebAssembly module and compares the SHA-256 values of their mzML outputs.

## Check the implementation

Run the native checks with the [repository Rust toolchain](../../rust-toolchain.toml). The [ANDI tests](../../crates/mzlab-lettori/tests/andi_ms.rs) check retention times against known values. The other targets cover counts, invalid input and base peaks.

```sh
cargo test -p mzlab-lettori --test andi_ms --test andi_counts --test andi_hostile --test andi_bpc
```

For the remaining checks, install the Python test extras in a virtual environment. The module comparison also needs Node, the wasm32-unknown-unknown target and wasm-bindgen-cli matching Cargo.lock. The browser check needs Playwright, Chromium and the [site build prerequisites](../agenti/test.md). It checks the module download, total ion chromatogram and spectrum in [Data](../../tests_e2e/e2e_lettori_modulo.py).

```sh
python3 -m pip install -e '.[test]'
MZLAB_GOLDEN_STRICT=1 python3 -m pytest -q -rs 'tests/test_lettori_parita.py::test_module_mzml_equals_the_cli_one[andi]'
python3 tools/verifica.py --only e2e_lettori_modulo
```

Record each result separately. If a toolchain is missing, report the affected check as unrun and name the missing tool. Strict mode turns a missing WebAssembly setup into a failure. The separate comparison against real vendor exports is outside this synthetic exercise. Do not count it as passed.
