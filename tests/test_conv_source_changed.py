"""Stop a real converter after it writes scans and change its source."""
import base64
import os
import signal
import struct
import subprocess
import time

import pytest

from cargo_util import cli_bin


def dataset(path):
    peaks = base64.b64encode(b"".join(struct.pack(">dd", 100 + i, 1000) for i in range(100)))
    with path.open("wb") as stream:
        stream.write(b'<?xml version="1.0"?><mzXML><msRun scanCount="8000">')
        for i in range(1, 8001):
            stream.write(
                f'<scan num="{i}" msLevel="1" peaksCount="100" polarity="+" scanType="Full" '
                f'centroided="1" retentionTime="PT{i}S">'.encode()
                + b'<peaks precision="64" byteOrder="network" contentType="m/z-int" compressionType="none">'
                + peaks + b'</peaks></scan>\n'
            )
        stream.write(b"</msRun></mzXML>")
    return peaks


@pytest.mark.skipif(os.name != "posix", reason="needs SIGSTOP and SIGCONT")
@pytest.mark.parametrize("change", ["overwrite", "replace", "grow", "disconnect"])
def test_changed_source_never_publishes(tmp_path, change):
    path = tmp_path / "sample.mzXML"
    peaks = dataset(path)
    other = base64.b64encode(b"".join(struct.pack(">dd", 100 + i, 2000) for i in range(100)))
    changed = path.read_bytes().replace(peaks, other)
    original = path.stat()
    out = tmp_path / "out"
    out.mkdir()
    target = out / "sample.mzML"
    if change != "overwrite":
        target.write_bytes(b"previous result")
    args = [cli_bin(), "file", "convert", path, "--out", out, "--json", "--fresh"]
    with subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
        try:
            deadline = time.monotonic() + 60
            while not any(p.stat().st_size > 150000 for p in out.rglob("*.part")):
                assert process.poll() is None and time.monotonic() < deadline
                time.sleep(0.002)
            process.send_signal(signal.SIGSTOP)
            try:
                assert os.WIFSTOPPED(os.waitpid(process.pid, os.WUNTRACED)[1])
                if change == "disconnect":
                    path.rename(tmp_path / "offline")
                elif change == "grow":
                    with path.open("ab") as stream:
                        stream.write(b"\n")
                elif change == "replace":
                    new = tmp_path / "replacement"
                    new.write_bytes(changed)
                    os.utime(new, ns=(original.st_atime_ns, original.st_mtime_ns))
                    new.replace(path)
                else:
                    with path.open("r+b") as stream:
                        stream.write(changed)
                if change in ("overwrite", "replace"):
                    assert path.stat().st_size == original.st_size
            finally:
                process.send_signal(signal.SIGCONT)
            stdout, stderr = process.communicate(timeout=60)
        finally:
            if process.poll() is None:
                process.kill()
    assert process.returncode == 8, (stdout, stderr)
    assert b"acquisition or copy" in stderr, stderr
    assert b"err.file.gone" in stderr, stderr
    assert not list(out.rglob("*.part"))
    assert not list((out / ".convert").rglob("*.mzML"))
    if change != "overwrite":
        assert target.read_bytes() == b"previous result"
    else:
        assert not target.exists()


def test_unchanged_source_publishes(tmp_path):
    path = tmp_path / "sample.mzXML"
    dataset(path)
    out = tmp_path / "out"
    subprocess.run([cli_bin(), "file", "convert", path, "--out", out, "--fresh"],
                   check=True, timeout=90)
    assert (out / "sample.mzML").read_bytes().count(b"<spectrum ") == 8000
    assert not list(out.rglob("*.part"))
