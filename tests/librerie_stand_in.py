"""Stand-ins of the Rust builder (`--example build`) and of `--example complete` for the tests of tools/librerie_pacchetti.py: they write files with the header of
a slim `.mzlib`, count the records they are given, note the options and write the `--report` JSON, so the packaging is tested without compiling the engine."""
import sys
from pathlib import Path

def stand_in(tmp_path: Path, size: int = 0):
    """(builder, completer) command lists. The builder takes IN[@N] OUT [--dedup --near --slim --report FILE --also IN[@N]...]; the completer appends 100 bytes to FILE."""
    calls = tmp_path / "calls.txt"
    b = tmp_path / "fake_builder.py"
    b.write_text(
        "import json, struct, sys\n"
        "a = sys.argv[1:]\n"
        "ins, flags, rep, pos, i = [], [], None, [], 0\n"
        "while i < len(a):\n"
        "    if a[i] == '--also': ins.append(a[i + 1]); i += 2\n"
        "    elif a[i] == '--report': rep = a[i + 1]; i += 2\n"
        "    elif a[i].startswith('--'): flags.append(a[i]); i += 1\n"
        "    else: pos.append(a[i]); i += 1\n"
        "ins = [pos[0]] + ins; out = pos[1]\n"
        "kept, total = [], 0\n"
        "for f in ins:\n"
        "    path, _, cap = f.rpartition('@') if f.rpartition('@')[2].isdigit() else (f, '', '')\n"
        "    t = open(path, encoding='utf-8').read()\n"
        "    n = t.count('END IONS') or t.count('\\n//') or t.count('Num Peaks')\n"
        "    kept.append({'file': path.replace(chr(92), '/').rsplit('/', 1)[-1] + ('@' + cap if cap else ''), 'kept': n}); total += n\n"
        f"open({str(calls)!r}, 'a').write(' '.join(k['file'] for k in kept) + ' | ' + ' '.join(flags) + '\\n')\n"
        "slim = '--slim' in flags\n"
        "h = b'MZLB' + struct.pack('<HHIIQII', 3 if slim else 2, 3 if slim else 1, total, 5, 2 * total, 0, 0) + struct.pack('<I', 0)\n"
        f"open(out, 'wb').write(h + b'x' * ({size} + total))\n"
        "if rep: open(rep, 'w').write(json.dumps({'inputs': kept, 'merged': 0, 'spectra': total, 'licenses': {'CC BY': total}, 'energies': {'one': total, 'several': 0, 'unstated': 0}}))\n")
    c = tmp_path / "fake_completer.py"
    c.write_text("import sys\nopen(sys.argv[1], 'ab').write(b'I' * 100)\n")
    return [sys.executable, str(b)], [sys.executable, str(c)]
