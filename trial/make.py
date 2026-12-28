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
        n: [look 1, shut 1, look 2, shut 2, look 3, shut 3, look 4, shut 4]
    name: ${{ matrix.n }}
    runs-on: windows-latest
    timeout-minutes: 28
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
out = [head, "      - run: python trial/phase.py install\n"]
for r in range(1, int(sys.argv[1]) + 1):
    for name, cmd in (("look", "rm.py look"), ("shut", "rm.py shut"), ("again", "phase.py again")):
        when = f"        if: ${{{{ startsWith(matrix.n, '{name} ') }}}}\n" if name != "again" else ""
        out.append(f"      - name: r{r} {name}\n{when}        timeout-minutes: 3\n        run: python trial/{cmd}\n")
Path(__file__).resolve().parents[1].joinpath(".github/workflows/trial-installer-hang.yml").write_text("".join(out))
