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
        n: [photo 1, fixed 11, fixed 12, fixed 13, fixed 14, fixed 15, fixed 16, fixed 17]
    name: ${{ matrix.n }}
    runs-on: windows-latest
    timeout-minutes: 32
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
out = [head, """      - name: two installers
        if: ${{ startsWith(matrix.n, 'cases ') || startsWith(matrix.n, 'photo ') || startsWith(matrix.n, 'fixed ') }}
        run: python trial/bundle.py
      - name: first install
        if: ${{ startsWith(matrix.n, 'fixed ') }}
        run: python trial/phase.py install
      - name: photo
        if: ${{ startsWith(matrix.n, 'photo ') }}
        run: python trial/photo.py
      - name: cases, limited user
        if: ${{ startsWith(matrix.n, 'cases ') }}
        continue-on-error: true
        run: python trial/limited.py
      - name: cases, with the fix
        if: ${{ startsWith(matrix.n, 'cases ') }}
        continue-on-error: true
        run: python crates/mzlab-desktop/tests/installer_check.py --installer fixed.exe --old setup.exe
      - name: cases, without the fix
        if: ${{ startsWith(matrix.n, 'cases ') }}
        continue-on-error: true
        run: python crates/mzlab-desktop/tests/installer_check.py --installer old.exe --old setup.exe
"""]
for r in range(1, int(sys.argv[1]) + 1):
    for name, kind, cmd in (("look", "look", "rm.py look"), ("shut", "shut", "rm.py shut"), ("start", "fixed", "phase.py start"), ("again", "", "phase.py again"), ("click", "fixed", "phase.py click"), ("uninstall", "fixed", "phase.py uninstall"), ("install", "fixed", "phase.py install")):
        when = f"startsWith(matrix.n, '{kind} ')" if kind else "startsWith(matrix.n, 'fixed ')"
        out.append(f"      - name: r{r} {name}\n        if: ${{{{ {when} }}}}\n        timeout-minutes: 3\n        run: python trial/{cmd}\n")
Path(__file__).resolve().parents[1].joinpath(".github/workflows/trial-installer-hang.yml").write_text("".join(out))
