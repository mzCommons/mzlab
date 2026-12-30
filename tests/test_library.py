"""The reference library tool (tools/library.py) against a fake `gh` that keeps the release in a folder: an item goes up cut in
parts and comes back with every byte and hash unchanged, several files travel as a tar, a damaged copy is refused."""
import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "library.py"

FAKE_GH = r'''#!/usr/bin/env python3
import hashlib, json, os, re, shutil, sys
from pathlib import Path
d = Path(os.environ["FAKE_GH_DIR"]); state = d / "state.json"
s = json.loads(state.read_text()) if state.exists() else {"releases": {}, "assets": []}
a = sys.argv[1:]
assert a[0] == "api", a
def save(): state.write_text(json.dumps(s))
url = next(x for x in a[1:] if x.startswith(("repos/", "https://")))
with open(d / "calls", "a") as c: c.write(url + "\n")
if m := re.fullmatch(r"repos/[^/]+/[^/]+/releases/tags/(.+)", url):
    r = s["releases"].get(m[1])
    if r is None: print("gh: Not Found (HTTP 404)", file=sys.stderr); sys.exit(1)
    print(json.dumps(r))
elif re.fullmatch(r"repos/[^/]+/[^/]+/releases", url):
    tag = next(x[9:] for x in a if x.startswith("tag_name="))
    s["releases"][tag] = {"id": len(s["releases"]) + 1, "tag_name": tag}; save(); print(json.dumps(s["releases"][tag]))
elif m := re.fullmatch(r"repos/[^/]+/[^/]+/releases/(\d+)/assets\?per_page=100(&page=(\d+))?", url):
    page = int(m[3] or 1); mine = [x for x in s["assets"] if x["rel"] == int(m[1])]
    print(json.dumps(mine[(page - 1) * 100: page * 100]))
elif "DELETE" in a and (m := re.fullmatch(r"repos/[^/]+/[^/]+/releases/assets/(\d+)", url)):
    s["assets"] = [x for x in s["assets"] if x["id"] != int(m[1])]; save()
elif m := re.fullmatch(r"repos/[^/]+/[^/]+/releases/assets/(\d+)", url):
    data = (d / m[1]).read_bytes()
    if b"\x1b[" in data[:64] and "--allow-escape-sequences" not in a:  # as gh 2.108 does
        print("the response contains terminal escape sequences; pass --allow-escape-sequences to output it anyway", file=sys.stderr); sys.exit(1)
    if b"\x1b[" not in data[:64] and "--allow-escape-sequences" in a: print("unknown flag: --allow-escape-sequences", file=sys.stderr); sys.exit(1)
    sys.stdout.buffer.write(data)
elif m := re.fullmatch(r"https://uploads.github.com/repos/[^/]+/[^/]+/releases/(\d+)/assets\?name=(.+)", url):
    src = a[a.index("--input") + 1]; i = max([x["id"] for x in s["assets"]], default=0) + 1
    data = Path(src).read_bytes()
    cuts = d / "cuts"  # uploads still to cut halfway, leaving a `starter` asset as GitHub does
    left = int(cuts.read_text()) if cuts.exists() else 0
    if left:
        cuts.write_text(str(left - 1)); data = data[: len(data) // 2]
    (d / str(i)).write_bytes(data)
    s["assets"].append({"id": i, "rel": int(m[1]), "name": m[2], "size": len(data), "state": "starter" if left else "uploaded", "digest": "sha256:" + hashlib.sha256(data).hexdigest()}); save()
    if left:
        print("gh: connection reset", file=sys.stderr); sys.exit(1)
    print(json.dumps(s["assets"][-1]))
else:
    print(f"fake gh: unknown {a}", file=sys.stderr); sys.exit(1)
'''


@pytest.fixture
def lib(tmp_path, monkeypatch):
    bin_dir, store, cache = tmp_path / "bin", tmp_path / "store", tmp_path / "cache"
    for p in (bin_dir, store):
        p.mkdir()
    gh = bin_dir / "gh"
    gh.write_text(FAKE_GH.replace("#!/usr/bin/env python3", f"#!{sys.executable}"))
    gh.chmod(gh.stat().st_mode | stat.S_IEXEC)
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setenv("MZLAB_LIBRARY_GH", str(gh))      # Windows does not run an extensionless script found on PATH
    monkeypatch.setenv("FAKE_GH_DIR", str(store))
    monkeypatch.setenv("MZLAB_LIBRARY_CACHE", str(cache))
    monkeypatch.setenv("MZLAB_LIBRARY_TAG", "library-test")

    def run(*args):
        r = subprocess.run([sys.executable, str(TOOL), *args], capture_output=True, text=True)
        return r.returncode, r.stdout, r.stderr
    run.cache, run.store = cache, store
    return run


def sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def test_a_big_file_goes_up_in_parts_and_comes_back_identical(lib, tmp_path):
    raw = tmp_path / "in" / "run 1.raw"
    raw.parent.mkdir()
    raw.write_bytes(os.urandom(10_000))
    code, out, err = lib("add", str(raw), "--access", "public", "--vendor", "Thermo", "--mode", "DDA", "--source", "invented",
                         "--license", "CC0", "--part-size", "4096")
    assert code == 0, err
    item = json.loads(out)["item"]
    assert [p["size"] for p in item["parts"]] == [4096, 4096, 1808] and item["files"][0]["sha256"] == sha(raw)
    code, out, err = lib("fetch", "run 1.raw", "--json")
    assert code == 0, err
    got = Path(json.loads(out)[0]["files"][0])
    assert got.read_bytes() == raw.read_bytes()
    # the second fetch reuses the copy; a damaged copy is found by verify
    assert lib("fetch", item["id"][:6])[0] == 0
    with open(got, "r+b") as f:
        f.write(bytes([raw.read_bytes()[0] ^ 1]))  # a zero byte is also possible in the random fixture
    code, out, _ = lib("verify")
    assert code == 1 and json.loads(out)["bad"] == {item["id"]: ["run 1.raw"]}


def test_several_files_travel_as_a_tar_with_their_tree(lib, tmp_path):
    d = tmp_path / "in" / "sample.d"
    (d / "sub").mkdir(parents=True)
    (d / "analysis.tdf").write_bytes(os.urandom(3000))
    (d / "sub" / "x.bin").write_bytes(b"x" * 10)
    code, out, err = lib("add", str(d), "--access", "private", "--vendor", "Bruker", "--source", "invented", "--license", "none")
    assert code == 0, err
    item = json.loads(out)["item"]
    assert item["packing"] == "tar" and {f["path"] for f in item["files"]} == {"sample.d/analysis.tdf", "sample.d/sub/x.bin"}
    code, out, err = lib("fetch", item["id"], "--json")
    assert code == 0, err
    root = Path(json.loads(out)[0]["dir"])
    assert (root / "sample.d" / "analysis.tdf").read_bytes() == (d / "analysis.tdf").read_bytes()


def test_a_folder_added_again_from_another_copy_still_comes_back(lib, tmp_path):
    """The same run unpacked again has other dates: its tar must be the same, and a record that names the hash of another tar must not lock the item."""
    items = []
    for n, date in (("one", 1_000_000_000), ("two", 1_100_000_000)):
        d = tmp_path / n / "sample.d"
        d.mkdir(parents=True)
        for f in ("analysis.baf", "x.bin"):
            (d / f).write_bytes(f.encode() * 50)
            os.utime(d / f, (date, date))
        code, out, err = lib("add", str(d), "--access", "private", "--vendor", "Bruker", "--source", "invented", "--license", "none", "--notes", n)
        assert code == 0, err
        items.append(json.loads(out)["item"])
    assert items[0]["id"] == items[1]["id"] and items[0]["parts"] == items[1]["parts"]
    iid = items[0]["id"]
    state = json.loads((lib.store / "state.json").read_text())
    record = next(x for x in state["assets"] if x["name"] == f"{iid}.json")
    f = lib.store / str(record["id"])
    f.write_text(f.read_text().replace(items[0]["parts"][0]["sha256"], "0" * 64))
    code, _, err = lib("fetch", iid)
    assert code == 0, err


def test_a_conversion_is_linked_to_its_original(lib, tmp_path):
    raw, mzml = tmp_path / "a.wiff", tmp_path / "a.mzML"
    raw.write_bytes(b"w" * 100)
    mzml.write_bytes(b"<mzML/>")
    code, out, _ = lib("add", str(raw), "--access", "private", "--vendor", "SCIEX", "--source", "own", "--license", "none")
    rid = json.loads(out)["added"]
    assert lib("add", str(mzml), "--access", "private", "--of", rid, "--tool", "msconvert 3", "--command", "msconvert a.wiff",
               "--variant", "profile")[0] == 0
    code, out, _ = lib("fetch", "a.wiff", "--with-conversions", "--json")
    assert code == 0 and [o["kind"] for o in json.loads(out)] == ["original", "conversion"]
    code, out, _ = lib("catalog")
    assert "profile (1)" in out and "SCIEX" in out
    # an upload of the same bytes again changes nothing
    assert lib("add", str(raw), "--access", "private", "--vendor", "SCIEX", "--source", "own", "--license", "none")[0] == 0
    assert len(json.loads((lib.store / "state.json").read_text())["assets"]) == 4


def test_assets_with_readable_names_are_recognized_by_their_hash(lib, tmp_path):
    """The releases may show readable names: every command works as before, and a rename makes nothing be downloaded or uploaded twice."""
    big, d, conv = tmp_path / "big.raw", tmp_path / "s.d", tmp_path / "big.mzML"
    big.write_bytes(os.urandom(9000))
    d.mkdir()
    (d / "a.bin").write_bytes(b"a" * 70)
    (d / "b.bin").write_bytes(b"b" * 80)
    conv.write_bytes(b"<mzML/>")
    own = ("--access", "public", "--vendor", "T", "--source", "s", "--license", "l")
    rid = json.loads(lib("add", str(big), *own, "--part-size", "4096")[1])["added"]
    assert lib("add", str(d), *own)[0] == 0
    assert lib("add", str(conv), "--access", "public", "--of", rid, "--tool", "t", "--command", "c", "--variant", "profile")[0] == 0
    before = lib("list", "--json", "--fresh")[1]

    state = json.loads((lib.store / "state.json").read_text())
    for x in state["assets"]:
        x["name"] = f"Maker_run-{x['id']}" + (".json" if x["name"].endswith(".json") else ".raw")
    (lib.store / "state.json").write_text(json.dumps(state))
    (lib.store / "calls").write_text("")
    assert sorted(json.loads(lib("list", "--json", "--fresh")[1]), key=lambda i: i["id"]) == json.loads(before)
    assert not [c for c in (lib.store / "calls").read_text().split() if "/releases/assets/" in c]      # the metadata was in the cache

    shutil.rmtree(lib.cache)
    code, out, err = lib("fetch", "big.raw", "a.bin", "--with-conversions", "--json")
    assert code == 0, err
    files = {Path(f).name: Path(f).read_bytes() for o in json.loads(out) for f in o["files"]}
    assert files == {"big.raw": big.read_bytes(), "a.bin": b"a" * 70, "b.bin": b"b" * 80, "big.mzML": b"<mzML/>"}
    assert lib("verify", "--remote")[0] == 0
    assert lib("add", str(big), *own, "--part-size", "4096")[0] == 0
    assert len(json.loads((lib.store / "state.json").read_text())["assets"]) == len(state["assets"])
    # an asset that no item names is still found, under the name it has
    state["assets"].append({**state["assets"][0], "id": 99, "name": "left.raw", "digest": "sha256:" + "0" * 64})
    (lib.store / "state.json").write_text(json.dumps(state))
    code, out, _ = lib("verify", "--remote")
    assert code == 1 and json.loads(out)["stray_assets"] == ["left.raw"]


def test_usage_errors_and_unknown_names(lib, tmp_path):
    f = tmp_path / "x.raw"
    f.write_bytes(b"1")
    assert lib("add", str(f), "--access", "public", "--vendor", "Thermo")[0] == 2           # no source, no license
    assert lib("add", str(f), "--access", "public", "--of", "abc")[0] == 2                  # a conversion without its command
    assert lib("add", str(f), "--access", "public", "--vendor", "T", "--source", "s", "--license", "l")[0] == 0
    assert lib("fetch", "nothing.raw")[0] == 3


def test_a_cut_upload_is_retried_and_an_incomplete_item_is_found_and_removed(lib, tmp_path):
    raw = tmp_path / "cut.raw"
    raw.write_bytes(os.urandom(9000))
    (lib.store / "cuts").write_text("1")
    code, out, err = lib("add", str(raw), "--access", "public", "--vendor", "T", "--source", "s", "--license", "l", "--part-size", "4096")
    assert code == 0 and "try 1 failed" in err
    assert lib("verify", "--remote")[0] == 0
    # an item whose part was left unfinished: fetch refuses it, verify --remote names it, remove deletes it
    other = tmp_path / "half.raw"
    other.write_bytes(os.urandom(5000))
    (lib.store / "cuts").write_text("3")
    assert lib("add", str(other), "--access", "public", "--vendor", "T", "--source", "s", "--license", "l")[0] == 1
    state = json.loads((lib.store / "state.json").read_text())
    assert [x["state"] for x in state["assets"] if x["name"].startswith(sha(other)[:16])] == []  # every cut copy was deleted
    iid = sha(other)[:16]
    meta = tmp_path / f"{iid}.json"
    meta.write_text(json.dumps({"schema": "library-item/1", "id": iid, "kind": "original", "packing": "none",
                                "files": [{"path": "half.raw", "size": 5000, "sha256": sha(other)}],
                                "parts": [{"asset": f"{iid}.00", "size": 5000, "sha256": sha(other)}]}))
    gh = lib.store.parent / "bin" / "gh"
    subprocess.run([sys.executable, str(gh), "api", "-X", "POST", "https://uploads.github.com/repos/o/r/releases/1/assets?name=" + meta.name,
                    "--input", str(meta)], check=True, capture_output=True)
    code, out, _ = lib("verify", "--remote")
    assert code == 1 and json.loads(out)["incomplete"] == {iid: [f"{iid}.00"]}
    code, _, err = lib("fetch", iid)
    assert code == 1 and "unfinished" in err
    assert lib("remove", sha(raw)[:16])[0] == 2          # a complete item needs --force
    code, out, _ = lib("remove", iid)
    assert code == 0 and json.loads(out)["removed"] == [f"{iid}.json"]
    assert lib("verify", "--remote")[0] == 0


def test_a_full_release_opens_the_next_and_both_are_read(lib, tmp_path, monkeypatch):
    monkeypatch.setenv("MZLAB_LIBRARY_SHELF", "4")   # two items of two assets fill a release
    meta = ("--access", "public", "--vendor", "Thermo", "--source", "invented", "--license", "CC0")
    for n in range(3):
        f = tmp_path / f"run{n}.raw"
        f.write_bytes(os.urandom(100))
        code, _, err = lib("add", str(f), *meta)
        assert code == 0, err
    assert list(json.loads((lib.store / "state.json").read_text())["releases"]) == ["library-test", "library-test-2"]
    code, out, _ = lib("list", "--json")
    assert code == 0 and len(json.loads(out)) == 3
    code, out, err = lib("fetch", "run2.raw")
    assert code == 0 and Path(out.strip()).read_bytes() == (tmp_path / "run2.raw").read_bytes(), err
    monkeypatch.setenv("MZLAB_LIBRARY_SHELF", "2")   # now the last one is full too: an item already there opens nothing and is not sent again
    code, _, err = lib("add", str(tmp_path / "run0.raw"), *meta)
    state = json.loads((lib.store / "state.json").read_text())
    assert code == 0 and "already in the release" in err and len(state["assets"]) == 6 and len(state["releases"]) == 2


def test_a_file_that_gh_takes_for_a_text_is_fetched(lib, tmp_path):
    f = tmp_path / "source" / "run b.raw"
    f.parent.mkdir()
    f.write_bytes(b"head \x1b[1m and more" * 20)
    code, _, err = lib("add", str(f), "--access", "public", "--vendor", "Waters", "--source", "invented", "--license", "none stated")
    assert code == 0, err
    code, out, err = lib("fetch", "run b.raw")
    assert code == 0 and Path(out.strip()).read_bytes() == f.read_bytes(), err


def test_a_linked_file_keeps_only_its_record_and_is_checked_when_fetched(lib, tmp_path):
    f = tmp_path / "source" / "run a.raw"
    f.parent.mkdir()
    f.write_bytes(os.urandom(500))
    meta = ("--access", "public", "--vendor", "Waters", "--source", "invented", "--license", "none stated")
    code, _, err = lib("add", str(f), *meta, "--link", f.as_uri())
    assert code == 0, err
    assert [a["name"][-5:] for a in json.loads((lib.store / "state.json").read_text())["assets"]] == [".json"]
    code, out, err = lib("fetch", "run a.raw")
    assert code == 0 and Path(out.strip()).read_bytes() == f.read_bytes(), err
    assert lib("verify", "--remote")[0] == 0
    f.write_bytes(os.urandom(500))   # the source changed the file
    shutil.rmtree(lib.cache / "items")
    code, _, err = lib("fetch", "run a.raw")
    assert code == 1 and "differ from the catalog" in err


def test_the_list_of_the_assets_is_read_once_and_again_when_it_is_old(lib, tmp_path):
    meta = ("--access", "public", "--vendor", "Thermo", "--source", "invented", "--license", "CC0")
    for n in range(2):
        f = tmp_path / f"run{n}.raw"
        # Random bytes can trigger the escape-sequence retry and add a second download.
        f.write_bytes(bytes(range(n, n + 100)))
        assert lib("add", str(f), *meta)[0] == 0

    def asked(*args):
        calls = lib.store / "calls"
        calls.write_text("")
        code, out, err = lib(*args)
        assert code == 0, err
        return calls.read_text().splitlines(), out

    saved = next(lib.cache.glob("assets-*.json"))
    saved.unlink()
    first, _ = asked("fetch", "run0.raw")
    assert any("per_page" in c for c in first)
    second, out = asked("fetch", "run1.raw")
    assert len(second) == 1 and "/releases/assets/" in second[0]   # the file alone
    assert Path(out.strip()).read_bytes() == (tmp_path / "run1.raw").read_bytes()
    assert asked("list")[0] == []
    assert any("per_page" in c for c in asked("list", "--fresh")[0])

    # another computer adds a run: the saved list does not have it, and is read again
    before = saved.read_bytes()
    (tmp_path / "run2.raw").write_bytes(b"third")
    assert lib("add", str(tmp_path / "run2.raw"), *meta)[0] == 0
    saved.write_bytes(before)
    calls, out = asked("fetch", "run2.raw")
    assert any("per_page" in c for c in calls) and Path(out.strip()).read_bytes() == b"third"
    os.utime(saved, (1, 1))
    assert any("per_page" in c for c in asked("list")[0])
