"""tools/install.sh offline: a local HTTP server stands in for releases/latest/download, a fake `uname` sets the platform.
Every run has a PATH of only the tools the script may use (one downloader at a time), so a hidden dependency fails here.
Checks the asset choice, the SHA256SUMS check, the distinct exit codes and that nothing is installed on a failure.
On Windows the script runs through Git's bash.exe: the sandbox bin holds one-line wrapper scripts (no symlink privilege,
no DLL next to a copied .exe) and every path handed to the script is the POSIX form Git Bash reads (`/c/...`)."""
from __future__ import annotations

import hashlib
import http.server
import io
import lzma
import os
import shutil
import subprocess
import sys
import tarfile
import threading
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools" / "install.sh"
sys.path.insert(0, str(ROOT / "tools"))
import note_release  # noqa: E402

CLI = [note_release.nomi("1.0.0")[k] for k in ("cli_x86_64", "cli_aarch64", "cli_mac", "cli_mac_intel", "cli_win")]
TOOLS = ["sh", "awk", "chmod", "cp", "head", "mkdir", "mktemp", "mv", "rm", "sha256sum", "tr", "cat", "tar"]
WINDOWS = os.name == "nt"


def git_root() -> Path:
    """Git for Windows root, found from git.exe (cmd/ or bin/ below it): `bash` in PATH may be the WSL launcher of System32."""
    git = shutil.which("git")
    assert git, "Git for Windows is needed: its bash.exe runs tools/install.sh"
    for d in Path(git).resolve().parents:
        if (d / "usr" / "bin" / "bash.exe").is_file():
            return d
    raise AssertionError(f"no usr/bin/bash.exe above {git}: install Git for Windows")


if WINDOWS:
    _GIT = git_root()
    TOOL_DIRS = os.pathsep.join(str(_GIT / d) for d in ("usr/bin", "ucrt64/bin", "mingw64/bin", "bin"))  # curl: ucrt64 (newer Git) or mingw64
    SHELL = str(_GIT / "usr" / "bin" / "bash.exe")
    SHEBANG = "#!/bin/sh"  # Git Bash resolves /bin/sh inside its own root
else:
    TOOL_DIRS = "/usr/bin:/bin:/usr/local/bin"
    SHELL = shutil.which("dash") or shutil.which("sh")
    SHEBANG = f"#!{SHELL}"


def px(p: Path | str) -> str:
    """The form the script and its fake tools read: C:\\a\\b -> /c/a/b under Git Bash, unchanged elsewhere."""
    q = Path(p).as_posix()
    return f"/{q[0].lower()}{q[2:]}" if WINDOWS and q[1:3] == ":/" else q


def tool(name: str) -> str:
    """The system copy first: a wrapper earlier in the developer's PATH may refuse to run outside its own shell."""
    return shutil.which(name, path=TOOL_DIRS) or shutil.which(name)  # Windows: a native curl.exe or wget.exe is the last resort


def write_script(path: Path, body: str) -> None:
    """Bytes, not write_text: Windows would turn \\n into \\r\\n and break the shebang."""
    path.write_bytes(f"{SHEBANG}\n{body}\n".encode())
    path.chmod(0o755)


def link_tool(real: str, dest: Path) -> None:
    """A symlink; Windows gets a wrapper script (a copied .exe would miss its DLLs, a link lacks the .exe suffix), and a
    POSIX filesystem that refuses symlinks gets a copy."""
    if WINDOWS:
        write_script(dest, f"exec '{px(real)}' \"$@\"")
        return
    try:
        os.symlink(real, dest)
    except OSError:
        shutil.copy2(real, dest)


def by_python(code: str) -> str:
    """A tool in Python, for what a computer may lack: xz on Windows and on a Mac, a tar that reads .xz alone on Linux."""
    return f"exec '{px(sys.executable)}' -c '{code}' \"$@\""


XZCAT = by_python("import lzma, sys; sys.stdout.buffer.write(lzma.decompress(sys.stdin.buffer.read()))")
MAC_TAR = by_python("import sys, tarfile; tarfile.open(sys.argv[2]).extract(sys.argv[3])")


def fake_binary(name: str) -> bytes:
    return f"#!/bin/sh\necho 'mzlab-cli 9.9.9 ({name})'\n".encode()


def packed_binary(name: str) -> bytes:
    """As tools/package_indexes.py pack: one member, `mzlab-cli`."""
    info, tar = tarfile.TarInfo("mzlab-cli"), io.BytesIO()
    info.size, info.mode = len(fake_binary(name)), 0o755
    with tarfile.open(fileobj=tar, mode="w", format=tarfile.USTAR_FORMAT) as t:
        t.addfile(info, io.BytesIO(fake_binary(name)))
    return lzma.compress(tar.getvalue())


class Server:
    """Serves `files` (name -> bytes) and records the requested paths."""

    def __init__(self):
        self.files: dict[str, bytes] = {}
        self.requests: list[str] = []
        outer = self

        class H(http.server.BaseHTTPRequestHandler):
            def do_GET(self):  # noqa: N802
                outer.requests.append(self.path)
                body = outer.files.get(self.path.lstrip("/"))
                self.send_response(200 if body is not None else 404)
                self.send_header("Content-Length", str(len(body or b"")))
                self.end_headers()
                self.wfile.write(body or b"")

            def log_message(self, *a):
                pass

        self.httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.url = f"http://127.0.0.1:{self.httpd.server_address[1]}/latest/download"
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()

    def release(self, sums: dict[str, str] | None = None, drop: tuple[str, ...] = (), packed: bool = False):
        """`packed`: the release also has the NAME.tar.xz files (older ones do not)."""
        body = {n: fake_binary(n) for n in CLI}
        if packed:
            body |= {f"{n}.tar.xz": packed_binary(n) for n in CLI if not n.endswith(".exe")}
        self.files = {f"latest/download/{n}": b for n, b in body.items() if n not in drop}
        lines = sums if sums is not None else {n: hashlib.sha256(b).hexdigest() for n, b in body.items()}
        self.files["latest/download/SHA256SUMS"] = "".join(f"{h}  {n}\n" for n, h in lines.items()).encode()


@pytest.fixture(scope="module")
def server():
    s = Server()
    yield s
    s.httpd.shutdown()


def sandbox(tmp: Path, system: str, machine: str, downloader: str | None, sysctl: str | None = None,
            drop: tuple[str, ...] = (), fakes: dict[str, str] | None = None) -> Path:
    """A bin folder with TOOLS minus `drop`, the downloader, a fake uname (and sysctl) and `fakes` (name -> script body)."""
    b = tmp / "bin"
    b.mkdir()
    for t in [t for t in TOOLS if t not in drop] + ([downloader] if downloader else []):
        link_tool(tool(t), b / t)
    for name, body in (({} if "xzcat" in drop else {"xzcat": XZCAT}) | (fakes or {})).items():
        write_script(b / name, body)
    write_script(b / "uname", f'case "$1" in -s) echo {system};; -m) echo {machine};; esac')
    if sysctl is not None:
        write_script(b / "sysctl", f"echo {sysctl}")
    return b


def run(tmp: Path, server: Server, *args: str, system="Linux", machine="x86_64", downloader="curl", sysctl=None, env=None,
        drop: tuple[str, ...] = (), fakes: dict[str, str] | None = None):
    b = sandbox(tmp, system, machine, downloader, sysctl, drop, fakes)
    e = {"PATH": px(b), "HOME": px(tmp / "home"), "MZLAB_BASE_URL": server.url, "NO_PROXY": "*", "no_proxy": "*"}
    if WINDOWS:  # Winsock and the temp folder of the MSYS runtime need these
        e.update({k: os.environ[k] for k in ("SYSTEMROOT", "TEMP", "TMP") if k in os.environ})
    e.update(env or {})
    server.requests.clear()
    sh = [SHELL, "--posix"] if WINDOWS else [SHELL]
    return subprocess.run([*sh, px(SCRIPT), *args], env=e, capture_output=True, text=True, timeout=60)


@pytest.mark.parametrize("packed", [False, True])
@pytest.mark.parametrize("downloader", ["curl", "wget"])
@pytest.mark.parametrize(
    "system,machine,sysctl,asset",
    [
        ("Linux", "x86_64", None, "mzlab-cli-linux-x86_64"),
        ("Linux", "aarch64", None, "mzlab-cli-linux-aarch64"),
        ("Darwin", "arm64", None, "mzlab-cli-macos-aarch64"),
        ("Darwin", "x86_64", "1", "mzlab-cli-macos-aarch64"),  # Rosetta shell on Apple silicon
        ("Darwin", "x86_64", "0", "mzlab-cli-macos-x86_64"),  # Intel Mac
        ("Darwin", "x86_64", None, "mzlab-cli-macos-x86_64"),  # Intel Mac too old for sysctl.proc_translated
    ],
)
def test_installs_the_verified_binary_of_the_platform(tmp_path, server, downloader, system, machine, sysctl, asset, packed):
    assert tool(downloader), f"{downloader} is needed by this test: install it (the CI runners have curl and wget)"
    assert asset in CLI
    server.release(packed=packed)
    r = run(tmp_path, server, system=system, machine=machine, downloader=downloader, sysctl=sysctl)
    assert r.returncode == 0, r.stderr
    dest = tmp_path / "home" / ".local" / "bin" / "mzlab-cli"
    assert dest.read_bytes() == fake_binary(asset) and os.access(dest, os.X_OK)
    assert r.stdout.splitlines() == [px(dest), f"mzlab-cli 9.9.9 ({asset})"]
    assert "matches SHA256SUMS" in r.stderr and "not in PATH" in r.stderr
    assert server.requests == ["/latest/download/SHA256SUMS", f"/latest/download/{asset}" + (".tar.xz" if packed else "")]
    assert [p.name for p in dest.parent.iterdir()] == ["mzlab-cli"]


@pytest.mark.parametrize("system,machine", [("Linux", "riscv64"), ("Darwin", "ppc"), ("MINGW64_NT-10.0", "x86_64")])
def test_unsupported_platform_exits_3_without_any_request(tmp_path, server, system, machine):
    server.release()
    r = run(tmp_path, server, system=system, machine=machine, sysctl="0" if system == "Darwin" else None)
    assert r.returncode == 3, r.stderr
    assert "no mzlab-cli binary for" in r.stderr and "cargo build --profile cli -p mzlab-cli" in r.stderr
    assert server.requests == []


def test_release_without_the_asset_exits_5(tmp_path, server):
    server.release(drop=("mzlab-cli-linux-x86_64",))
    r = run(tmp_path, server)
    assert r.returncode == 5, r.stderr
    assert "the release has no asset mzlab-cli-linux-x86_64" in r.stderr and "HTTP 404" in r.stderr
    assert not (tmp_path / "home" / ".local").exists()


def test_checksum_differs_exits_7_and_keeps_the_installed_binary(tmp_path, server):
    server.release(sums={n: "0" * 64 for n in CLI})
    old = tmp_path / "home" / ".local" / "bin" / "mzlab-cli"
    old.parent.mkdir(parents=True)
    old.write_bytes(b"old")
    r = run(tmp_path, server)
    assert r.returncode == 7, r.stderr
    assert "checksum differs for mzlab-cli-linux-x86_64" in r.stderr and "nothing installed" in r.stderr
    assert old.read_bytes() == b"old" and [p.name for p in old.parent.iterdir()] == ["mzlab-cli"]


@pytest.mark.parametrize("drop", [("xzcat",), ("tar",)])
def test_without_xz_or_tar_the_plain_binary_is_installed(tmp_path, server, drop):
    server.release(packed=True)
    r = run(tmp_path, server, drop=drop)
    assert r.returncode == 0, r.stderr
    assert server.requests[-1] == "/latest/download/mzlab-cli-linux-x86_64"


@pytest.mark.parametrize("wrong", ["mzlab-cli-linux-x86_64.tar.xz", "mzlab-cli-linux-x86_64"])
def test_packed_binary_is_checked_before_and_after_unpacking(tmp_path, server, wrong):
    n = "mzlab-cli-linux-x86_64"
    right = {n: fake_binary(n), f"{n}.tar.xz": packed_binary(n)}
    server.release(packed=True, sums={k: "0" * 64 if k == wrong else hashlib.sha256(b).hexdigest() for k, b in right.items()})
    r = run(tmp_path, server)
    assert r.returncode == 7 and f"checksum differs for {wrong}:" in r.stderr
    assert not (tmp_path / "home" / ".local").exists()


def test_the_tar_of_a_mac_reads_the_packed_file_alone(tmp_path, server):
    server.release(packed=True)
    r = run(tmp_path, server, system="Darwin", machine="arm64", drop=("xzcat", "tar"), fakes={"tar": MAC_TAR})
    assert r.returncode == 0, r.stderr
    assert server.requests[-1] == "/latest/download/mzlab-cli-macos-aarch64.tar.xz"


def test_packed_file_that_does_not_unpack_exits_8(tmp_path, server):
    n = "mzlab-cli-linux-x86_64"
    server.release(packed=True, sums={n: "0" * 64, f"{n}.tar.xz": hashlib.sha256(b"not xz").hexdigest()})
    server.files[f"latest/download/{n}.tar.xz"] = b"not xz"
    r = run(tmp_path, server)
    assert r.returncode == 8 and f"cannot unpack {n}.tar.xz" in r.stderr
    assert not (tmp_path / "home" / ".local").exists()


def test_asset_missing_from_sha256sums_exits_7(tmp_path, server):
    server.release(sums={"mzlab-cli-linux-aarch64": "0" * 64})
    r = run(tmp_path, server)
    assert r.returncode == 7 and "SHA256SUMS does not list mzlab-cli-linux-x86_64" in r.stderr


def test_release_without_sha256sums_exits_7(tmp_path, server):
    server.release()
    del server.files["latest/download/SHA256SUMS"]
    r = run(tmp_path, server)
    assert r.returncode == 7 and "the release has no SHA256SUMS" in r.stderr
    assert not (tmp_path / "home" / ".local").exists()


def test_no_server_exits_6(tmp_path, server):
    server.release()
    r = run(tmp_path, server, env={"MZLAB_BASE_URL": "http://127.0.0.1:9/latest/download"})
    assert r.returncode == 6 and "failed (no response)" in r.stderr


def test_no_downloader_exits_4(tmp_path, server):
    server.release()
    r = run(tmp_path, server, downloader=None)
    assert r.returncode == 4 and "neither curl nor wget" in r.stderr


def test_macos_without_sha256sum_verifies_with_shasum(tmp_path, server):
    server.release()
    log = tmp_path / "shasum.log"
    shasum = f'echo "$@" >> \'{px(log)}\'\n[ "$1 $2" = "-a 256" ] || exit 9\nexec \'{px(tool("sha256sum"))}\' "$3"'
    r = run(tmp_path, server, system="Darwin", machine="arm64", drop=("sha256sum",), fakes={"shasum": shasum})
    assert r.returncode == 0, r.stderr
    assert "matches SHA256SUMS" in r.stderr and log.read_text().startswith("-a 256 ")
    assert (tmp_path / "home" / ".local" / "bin" / "mzlab-cli").read_bytes() == fake_binary("mzlab-cli-macos-aarch64")


def test_no_sha256_tool_exits_4_without_any_request(tmp_path, server):
    server.release()
    r = run(tmp_path, server, drop=("sha256sum",))
    assert r.returncode == 4 and "neither sha256sum nor shasum" in r.stderr
    assert server.requests == [] and not (tmp_path / "home" / ".local").exists()


@pytest.mark.parametrize("mirror", [False, True])
def test_curl_is_https_only_toward_github(tmp_path, server, mirror):
    log = tmp_path / "curl.log"
    curl = f"printf '%s\\n' \"$@\" > '{px(log)}'\nprintf 404"
    r = run(tmp_path, server, downloader=None, fakes={"curl": curl}, env=None if mirror else {"MZLAB_BASE_URL": ""})
    assert r.returncode == 5, r.stderr
    args = log.read_text().splitlines()
    if mirror:
        assert "--proto" not in args and args[-1].startswith("http://127.0.0.1:")
    else:
        assert args[args.index("--proto") + 1] == "=https" and args[args.index("--proto-redir") + 1] == "=https"
        assert args[-1] == "https://github.com/mzCommons/mzlab/releases/latest/download/mzlab-cli-linux-x86_64"


def test_dry_run_downloads_nothing_and_names_the_urls(tmp_path, server):
    server.release()
    r = run(tmp_path, server, "--dry-run", "--version", "v1.2.3", "--dir", px(tmp_path / "d"), env={"MZLAB_BASE_URL": ""})
    assert r.returncode == 0, r.stderr
    kv = dict(line.split("=", 1) for line in r.stdout.splitlines())
    assert kv["url"] == "https://github.com/mzCommons/mzlab/releases/download/v1.2.3/mzlab-cli-linux-x86_64"
    assert kv["sums"].endswith("/v1.2.3/SHA256SUMS") and kv["target"] == px(tmp_path / "d" / "mzlab-cli")
    assert server.requests == [] and not (tmp_path / "d").exists()


def test_default_url_is_the_latest_release(tmp_path, server):
    r = run(tmp_path, server, "--dry-run", env={"MZLAB_BASE_URL": ""})
    kv = dict(line.split("=", 1) for line in r.stdout.splitlines())
    assert kv["url"] == "https://github.com/mzCommons/mzlab/releases/latest/download/mzlab-cli-linux-x86_64"
    assert kv["target"] == px(tmp_path / "home" / ".local" / "bin" / "mzlab-cli")


def test_wrong_usage_exits_2(tmp_path, server):
    r = run(tmp_path, server, "--bogus")
    assert r.returncode == 2 and "unknown argument: --bogus" in r.stderr


def test_release_workflow_attaches_the_names_the_script_fetches():
    yml = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
    for n in CLI:
        assert f"' {n}\n" in yml, n
