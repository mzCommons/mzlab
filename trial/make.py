"""Trial only: writes the workflow, one step per phase. make.py ROUNDS"""
import sys
from pathlib import Path
head = '''# Trial only, never merge: written by trial/make.py. One step per phase: the step that stays open is the phase where the machine stands still.
name: trial-installer-hang
on:
  push:
    branches: [claude/diag-installer-hang]
permissions:
  contents: read
concurrency:
  group: trial-installer-hang
  cancel-in-progress: true
jobs:
  hang:
    strategy:
      fail-fast: false
      max-parallel: 4
      matrix:
        n: [full 1, full 2, noapp 1, nouninstall 1, full 3, full 4, noapp 2, nouninstall 2, noapp 3, nouninstall 3, noapp 4, nouninstall 4]
    name: ${{ matrix.n }}
    runs-on: windows-latest
    timeout-minutes: 20
    defaults:
      run:
        shell: cmd
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
      - uses: actions/setup-python@6d4fd22b20465ccc0f7354476588e8df7c9ca0e0
        with:
          python-version: "3.13"
      - name: prepare
        run: |
          pip install --quiet numpy
          curl -sfLo setup.exe https://github.com/mzCommons/mzlab/releases/download/v1.4.0/mzLab-1.4.0-Windows.exe
          python trial/phase.py prepare
'''
out = [head]
for r in range(1, int(sys.argv[1]) + 1):
    for phase, but in (("install", ""), ("start", "noapp"), ("again", ""), ("click", "noapp"), ("uninstall", "nouninstall")):
        out.append(f"      - name: r{r} {phase}\n" + (f"        if: ${{{{ !startsWith(matrix.n, '{but} ') }}}}\n" if but else "") + f"        timeout-minutes: 3\n        run: python trial/phase.py {phase}\n")
Path(__file__).resolve().parents[1].joinpath(".github/workflows/trial-installer-hang.yml").write_text("".join(out))
