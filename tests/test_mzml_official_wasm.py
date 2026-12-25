"""The official mzML samples of the HUPO-PSI repository (1.1, the 0.99 and 0.93 drafts) and ProteoWizard's `small.pwiz.1.1.mzML` as tests
(queue row MZML-OFFICIAL-SAMPLES). The files are fetched from pinned commits listed in `tests/data/mzml_official/manifest.json`, checked by
SHA-256 and kept in `target/mzml-official/`: they are never stored in git. For each one, `mzlab-cli file info` gives the spectra by level and
the chromatograms of an independent count of the XML (stdlib only); the engine .wasm (the site's route) writes the same `.mzidx` bytes as
`mzlab-cli file index`; the twins of a family (one sample in several draft versions) read alike. A file with a `gap` must still fail with the
recorded error, so the row that fixes it also updates the manifest. Without network, cargo, wasm-bindgen or node the module is skipped on a
developer machine; in CI (GITHUB_ACTIONS) a missing tool or a failed download fails."""
import hashlib
import json
import re
import subprocess
import time
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest
from cargo_util import CI, build, cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = json.loads((ROOT / "tests/data/mzml_official/manifest.json").read_text(encoding="utf-8"))
FILES = {f["name"]: f for f in MANIFEST["files"]}
CACHE = ROOT / "target/mzml-official"   # test.yml and notte.yml keep this folder between runs (key: the manifest), so a host that is down is no red
PAUSES = (0, 10, 40) if CI else (0,)

WASM, test_the_tools_are_there_in_ci = wasm_leg()   # only the site leg needs wasm-bindgen and node


def sources(entry):
    """The original address, the pinned copies, and for a file of GitHub the same commit on a second host (jsDelivr): raw.githubusercontent.com answers 503 for minutes at a time."""
    urls = [entry["url"], *entry.get("mirrors", [])]
    second = [re.sub(r"^https://raw\.githubusercontent\.com/([^/]+/[^/]+)/([0-9a-f]{40})/", r"https://cdn.jsdelivr.net/gh/\1@\2/", u) for u in urls]
    return [*urls, *(u for u in second if u not in urls)]


def fetch(entry):
    """The cached copy of ENTRY, downloaded when missing or when its SHA-256 differs from the manifest."""
    dst = CACHE / entry["name"]
    if dst.exists() and hashlib.sha256(dst.read_bytes()).hexdigest() == entry["sha256"]:
        return dst
    data, last = None, None
    # the original host first, then the pinned copies; again after a pause in CI: these hosts answer 503 for some seconds at a time
    for wait in PAUSES:
        time.sleep(wait)
        for url in sources(entry):
            try:
                with urllib.request.urlopen(url, timeout=60) as r:
                    data = r.read()
            except OSError as e:
                last = (url, e)
                continue
            if hashlib.sha256(data).hexdigest() == entry["sha256"]:
                break
            data = None
        if data is not None:
            break
    if data is None:
        if CI:
            raise AssertionError(f"{entry['name']}: no source gave the pinned file (last: {last})")
        pytest.skip(f"no network or changed file for {entry['url']}: {last}")
    assert hashlib.sha256(data).hexdigest() == entry["sha256"], f"{entry['name']}: the pinned file changed"
    CACHE.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(data)
    return dst


class Files(dict):
    """name -> path, fetched at the first use: a sample no host gives fails its own tests, not those of the other samples. The outcome is kept, so it is asked once."""
    def __init__(self):
        super().__init__()
        self.lost = {}

    def __missing__(self, name):
        if name in self.lost:
            raise self.lost[name]
        try:
            self[name] = fetch(FILES[name])
        except (AssertionError, pytest.skip.Exception) as e:
            self.lost[name] = e
            raise
        return self[name]


@pytest.fixture(scope="module")
def files():
    return Files()


def test_a_sample_no_host_gives_fails_alone_and_is_asked_once(monkeypatch):
    asked = []
    good, bad = sorted(FILES)[:2]

    def fake(entry):
        asked.append(entry["name"])
        if entry["name"] == bad:
            raise AssertionError(f"{bad}: no source gave the pinned file")
        return Path(entry["name"])
    monkeypatch.setitem(globals(), "fetch", fake)
    got = Files()
    for _ in range(2):
        with pytest.raises(AssertionError, match="no source"):
            got[bad]
        assert got[good] == Path(good)
    assert asked == [bad, good]


def xml_counts(path):
    """Spectra by MS level and chromatograms, read from the XML alone: the msLevel term, else the msLevel attribute of the drafts, else 1."""
    levels, chroms = {}, 0
    for _, el in ET.iterparse(path):
        tag = el.tag.rsplit("}", 1)[-1]
        if tag == ("scan" if path.suffix == ".mzXML" else "spectrum"):   # mzXML scans (flat in the samples), else mzML and mzData spectra
            terms = {c.get("accession"): c.get("value") for c in el.iter() if c.tag.rsplit("}", 1)[-1] == "cvParam"}
            if {"MS:1000804", "MS:1000805", "MS:1000806"} & terms.keys():   # an optical spectrum is not a scan
                el.clear()
                continue
            lv = terms.get("MS:1000511") or el.get("msLevel") or next((c.get("msLevel") for c in el.iter() if c.get("msLevel")), None) or "1"
            levels[lv] = levels.get(lv, 0) + 1
            el.clear()
        elif tag == "chromatogram":
            chroms += 1
            el.clear()
    return levels, chroms


def info(path):
    p = subprocess.run([str(cli_bin()), "file", "info", str(path), "--json"], capture_output=True, encoding="utf-8")
    return p.returncode, json.loads(p.stdout), p.stderr


def items(doc):
    return [i["info"] for s in doc["files"][0]["samples"] for i in s["items"]["items"]]


@pytest.mark.parametrize("name", sorted(FILES))
def test_the_manifest_counts_are_the_xml_counts(files, name):
    levels, chroms = xml_counts(files[name])
    assert (levels, chroms) == (FILES[name]["spectra"], FILES[name]["chromatograms"])


@pytest.mark.parametrize("name", sorted(FILES))
def test_the_cli_reads_each_sample_like_the_xml(files, name):
    entry = FILES[name]
    code, doc, err = info(files[name])
    # the drafts stored arrays big-endian: a sound file reads whole and silent, a file wrong in itself warns
    assert ("warn.file.damaged" in err) == ("damaged" in entry or bool(entry.get("gap", {}).get("partial"))) or "excerpt" in entry, err
    if "excerpt" in entry:   # whole sample read, header declares more spectra than the excerpt holds
        assert code == 3 and "warn.file.truncated" in err, err
        part = doc["files"][0]["samples"][0]["partial"]
        assert (part["declared"], part["read"], part["cause"]) == (entry["excerpt"]["declared"], entry["excerpt"]["read"], "warn.file.truncated")
        return
    if "gap" in entry:
        if entry["gap"].get("partial"):   # a gap that reads in part (exit 3, some spectra lost) and has no error key
            assert code == 3 and doc["files"][0]["samples"][0].get("partial"), f"{name} now reads whole: remove its gap ({entry['gap']['row']}) from the manifest"
            return
        assert (code, doc.get("error_key")) != (0, None), f"{name} now opens: remove its gap ({entry['gap']['row']}) from the manifest"
        assert doc["error_key"] == entry["gap"]["error"], f"{name}: the error changed"
        return
    # a sample read in part says so with exit 3 and a `partial` key; any other sample exits 0
    partial = doc["files"][0]["samples"][0].get("partial")
    assert code == (3 if partial else 0), doc
    got = items(doc)
    by_level = {"1": sum(i["ms1"] for i in got)}
    ms2 = sum(i["ms2"] for i in got)
    if ms2:
        by_level[str(max(i["max_level"] for i in got))] = ms2
    # a file with no MS1 spectrum (the 0.99 SRM samples) has no "1" entry in the manifest
    assert {k: v for k, v in by_level.items() if v} == entry["spectra"]
    assert {i["chromatograms"] for i in got} == {entry["chromatograms"]}


@pytest.mark.parametrize("family", MANIFEST["families"], ids=lambda f: f[0])
def test_the_versions_of_one_sample_read_alike(files, family):
    keep = ("scans", "ms1", "ms2", "rt_min", "rt_max", "mz_min", "mz_max", "mz2_min", "mz2_max", "polarity", "precursors", "chromatograms", "kind")
    seen = [[{k: i[k] for k in keep} for i in items(info(files[n])[1])] for n in family]
    assert all(s == seen[0] for s in seen), family


@pytest.fixture(scope="module")
def engine(tmp_path_factory):
    w = tmp_path_factory.mktemp("mzml_official")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "eng"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")))
    build("-p", "mzlab-cli")
    return w


# the route of the site (idx-worker.js): `prepare_upload` reads the scan table, `build_mzidx` writes the .mzidx
NODE = """const [dir, mzml, out] = process.argv.slice(2);
const w = require(dir + '/mzlab_wasm.js'), fs = require('fs'), b = fs.readFileSync(mzml), fd = fs.openSync(out, 'w');
const read = (o, n) => b.subarray(o, o + n);
const p = Array.from(w.prepare_upload(b.length, read, 'sample.mzML', undefined, undefined, 0));
w.build_mzidx(b.length, read, (o, d) => fs.writeSync(fd, d, 0, d.length, o), p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], 256, undefined, undefined, 0, undefined);
fs.closeSync(fd);"""


@WASM
@pytest.mark.parametrize("name", sorted(n for n, e in FILES.items() if "gap" not in e and "excerpt" not in e))
def test_the_site_indexes_each_sample_like_the_cli(files, engine, name):
    src = engine / "sample.mzML"   # one name on both sides: the .mzidx records it
    src.write_bytes(files[name].read_bytes())
    (engine / "run.js").write_text(NODE, encoding="utf-8")
    out = engine / "wasm.mzidx"
    p = subprocess.run(["node", str(engine / "run.js"), str(engine / "eng"), str(src), str(out)], capture_output=True, encoding="utf-8")
    assert p.returncode == 0, p.stderr[-1500:]
    cache = engine / f"cache_{name}"
    q = subprocess.run([str(cli_bin()), "file", "index", str(src), "--cache", str(cache)], capture_output=True, encoding="utf-8")
    # exit 3 = a named partial read (a sample with damaged parts); the index is still written
    assert q.returncode == 0 or (q.returncode == 3 and "warn." in q.stderr), q.stderr[-1500:]
    key = json.loads(q.stdout)["files"][0]["key"]
    assert out.read_bytes() == (cache / key).read_bytes()
