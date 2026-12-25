"""Pages library reuse needs a trusted push and a complete, intact package tree.
Use two synthetic pieces per package to check the digest of the joined bytes too.
"""
import hashlib
import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import ci_pages_lib as ci  # noqa: E402

IDS = ("mzlab-pos", "mzlab-neg")
REPO = "mzCommons/mzlab"
RUN = {"path": ".github/workflows/pages.yml", "head_repository": {"full_name": REPO},
       "head_branch": "main", "event": "push", "conclusion": "success", "id": 17}


def metadata(data):
    return {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def save(root, libraries):
    catalog = {"format": "libraries/2", "libraries": libraries}
    (root / "catalogo.json").write_text(json.dumps(catalog), encoding="utf-8")


OPTIONAL = ("mzlab-ei", "mzlab-mona", "mzlab-gnps-pos", "mzlab-gnps-neg")                 # the GC-EI package holds MassBank records only


def build(tmp_path, ids):
    libs = []
    for key in ids:
        (tmp_path / key).mkdir()
        license_file = f"{key}/LICENSE.txt"
        (tmp_path / license_file).write_text("Synthetic license", encoding="utf-8")
        pieces = []
        chunks = [key.encode(), b"end"]
        for i, data in enumerate(chunks):
            name = f"{key}/{i:03}.bin"
            (tmp_path / name).write_bytes(data)
            pieces.append({"file": name, **metadata(data)})
        libs.append({"id": key, "license_file": license_file, "pieces": pieces, "index": "rebuild", "full": {"size": 10, "sha256": "0" * 64}, "contributors": dict.fromkeys((("MoNA",) if key == "mzlab-mona" else ("GNPS",) if key.startswith("mzlab-gnps") else ("MassBank Europe",)) if key in OPTIONAL else ci.REQUIRED_SOURCES, 3), **metadata(b"".join(chunks))})
    save(tmp_path, libs)
    return libs


@pytest.fixture
def libraries(tmp_path):
    return build(tmp_path, IDS)


def test_the_gc_ei_package_is_optional_and_nothing_else_is(tmp_path):
    build(tmp_path, IDS + ("mzlab-ei",))
    assert ci.valid(tmp_path)


def test_the_packages_of_the_other_gnps_libraries_are_optional_and_need_their_source(tmp_path):
    libs = build(tmp_path, IDS + ("mzlab-gnps-pos", "mzlab-gnps-neg"))
    assert ci.valid(tmp_path)
    libs[2]["contributors"] = {"MassBank Europe": 1}
    save(tmp_path, libs)
    assert not ci.valid(tmp_path)


def test_the_mona_lc_package_is_optional_too(tmp_path):
    build(tmp_path, IDS + ("mzlab-ei", "mzlab-mona"))
    assert ci.valid(tmp_path)


def test_an_unknown_package_is_refused(tmp_path):
    build(tmp_path, IDS + ("mzlab-unknown",))
    assert not ci.valid(tmp_path)


def test_complete_tree(tmp_path, libraries):
    assert ci.valid(tmp_path)


@pytest.mark.parametrize("name", ["catalogo.json", "mzlab-neg/001.bin", "mzlab-pos/LICENSE.txt"])
def test_missing_file(tmp_path, libraries, name):
    (tmp_path / name).unlink()
    assert not ci.valid(tmp_path)


@pytest.mark.parametrize("name,data", [
    ("catalogo.json", b"{"), ("catalogo.json", b"[]"), ("mzlab-pos/001.bin", b"bad"),
    ("mzlab-neg/LICENSE.txt", b""), ("extra.txt", b"x"), ("mzlab-pos/002.bin", b"x"),
])
def test_corrupt_or_unexpected_file(tmp_path, libraries, name, data):
    (tmp_path / name).write_bytes(data)
    assert not ci.valid(tmp_path)


@pytest.mark.parametrize("change", ["no_gnps", "no_contributors", "full_not_a_dict"])
def test_bundle_built_without_a_source_is_not_reused(tmp_path, libraries, change):
    lib = libraries[0]
    if change == "no_gnps":
        del lib["contributors"]["GNPS"]
    elif change == "no_contributors":
        del lib["contributors"]
    else:
        lib["full"] = [1]
    save(tmp_path, libraries)
    assert not ci.valid(tmp_path)


def test_a_source_that_was_supplied_but_kept_no_record_does_not_block_the_reuse(tmp_path, libraries):
    libraries[0]["contributors"]["GNPS"] = 0
    save(tmp_path, libraries)
    assert ci.valid(tmp_path)


@pytest.mark.parametrize("level", ["library", "piece"])
@pytest.mark.parametrize("field", ["size", "sha256"])
def test_wrong_metadata(tmp_path, libraries, level, field):
    entry = libraries[0] if level == "library" else libraries[0]["pieces"][0]
    entry[field] = 123 if field == "size" else "0" * 64
    save(tmp_path, libraries)
    assert not ci.valid(tmp_path)


@pytest.mark.parametrize("case", ["missing", "duplicate", "empty", "no_license", "no_pieces"])
def test_incomplete_catalog(tmp_path, libraries, case):
    if case == "missing":
        libraries.pop()
    elif case == "duplicate":
        libraries.append(libraries[0])
    elif case == "empty":
        libraries.clear()
    elif case == "no_license":
        del libraries[0]["license_file"]
    else:
        libraries[0]["pieces"] = []
    save(tmp_path, libraries)
    assert not ci.valid(tmp_path)


@pytest.mark.parametrize("field", ["file", "license_file"])
def test_traversal_even_when_bytes_match(tmp_path, libraries, field):
    entry = libraries[0]["pieces"][0] if field == "file" else libraries[0]
    entry[field] = "mzlab-pos/../" + entry[field]
    save(tmp_path, libraries)
    assert not ci.valid(tmp_path)


def test_successful_main_push():
    assert ci.trusted_run(RUN, REPO)


@pytest.mark.parametrize("field", list(RUN))
def test_missing_run_field(field):
    assert not ci.trusted_run({k: v for k, v in RUN.items() if k != field}, REPO)


@pytest.mark.parametrize("field,value", [
    ("id", 0), ("id", -1), ("id", True), ("id", "17"), ("id", 1.5),
    ("path", ".github/workflows/test.yml"), ("head_repository", {"full_name": "fork/mzlab"}),
    ("head_repository", None), ("head_repository", {}), ("head_branch", "other"),
    ("event", "pull_request"), ("event", "workflow_dispatch"), ("conclusion", "failure"),
    ("conclusion", "cancelled"), ("conclusion", None),
])
def test_untrusted_run(field, value):
    assert not ci.trusted_run({**RUN, field: value}, REPO)


@pytest.mark.parametrize("name,expired,digest,expected", [
    ("pages-packages-lib-hash", False, "sha256:abc", 17),
    ("pages-packages-lib-old", False, "sha256:abc", None),
    ("pages-packages-lib-hash", True, "sha256:abc", None),
    ("pages-packages-lib-hash", False, None, None),
])
def test_lookup(monkeypatch, name, expired, digest, expected):
    def api(cmd, **kwargs):
        assert cmd[:2] == ["gh", "api"]
        if "workflows/pages.yml/runs?" in cmd[-1]:
            result = {"workflow_runs": [RUN]}
        else:
            assert cmd[-1] == f"repos/{REPO}/actions/runs/17/artifacts"
            result = {"artifacts": [{"name": name, "expired": expired, "digest": digest}]}
        return ci.subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(result))

    monkeypatch.setattr(ci.subprocess, "run", api)
    assert ci.previous(REPO, "pages-packages-lib-hash") == expected


def test_api_failure_rebuilds(monkeypatch):
    def timeout(*args, **kwargs):
        raise ci.subprocess.TimeoutExpired("gh", 15)
    monkeypatch.setattr(ci.subprocess, "run", timeout)
    assert ci.previous(REPO, "pages-packages-lib-hash") is None


@pytest.mark.parametrize("outcome", ["success", "failure"])
def test_staging(tmp_path, libraries, outcome):
    import os
    work = tmp_path / "workspace"
    (work / "site/static").mkdir(parents=True)
    (work / "previous-libraries").mkdir()
    staged = work / "previous-libraries/librerie"
    staged.mkdir()
    for path in tmp_path.iterdir():
        if path != work:
            path.rename(staged / path.name)
    output = work / "result"
    output.touch()
    ci.subprocess.run([sys.executable, ci.__file__, "restore", outcome], cwd=work, check=True,
                      env={**os.environ, "GITHUB_OUTPUT": str(output)})
    assert (work / "site/static/librerie").exists() == (outcome == "success")
    assert output.read_text() == ("hit=true\n" if outcome == "success" else "")


def test_skip_partial_in_favour_of_older_complete_run(monkeypatch):
    def api(cmd, **kwargs):
        if "workflows/pages.yml/runs?" in cmd[-1]:
            result = {"workflow_runs": [dict(RUN, id=18), RUN]}
        else:
            name = "partial" if "/18/" in cmd[-1] else "match"
            result = {"artifacts": [{"name": name, "expired": False, "digest": "sha256:abc"}]}
        return ci.subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(result))

    monkeypatch.setattr(ci.subprocess, "run", api)
    assert ci.previous(REPO, "match") == 17


def test_release_saves_only_a_verified_bundle():
    """release.yml validates the restored bundle and saves a new one only after `check` says it is complete."""
    text = (Path(__file__).resolve().parent.parent / ".github/workflows/release.yml").read_text(encoding="utf-8")
    assert "python tools/ci_pages_lib.py cache" in text and "python tools/ci_pages_lib.py check" in text
    save = text[text.index("- name: Save the packages in the cache"):]
    assert "steps.verified.outputs.complete == 'true'" in save[:400]
    assert "steps.libcache.outputs.cache-hit" not in text


def test_optional_transport_requires_both_representations(tmp_path, libraries):
    data = b"wire"
    path = "mzlab-pos/zstd/000.bin"
    (tmp_path / path).parent.mkdir()
    (tmp_path / path).write_bytes(data)
    libraries[0]["transport"] = {"format": "mzlt/1", **metadata(data), "pieces": [{"file": path, **metadata(data)}]}
    save(tmp_path, libraries)
    assert ci.valid(tmp_path)
    (tmp_path / path).write_bytes(b"oops")
    assert not ci.valid(tmp_path)


def test_the_release_zips_keep_one_complete_form_of_each_package(tmp_path, libraries):
    assert ci.one_form(tmp_path) == 0                       # nothing to leave out: the catalog is not rewritten
    data, path = b"wire", "mzlab-pos/zstd/000.bin"
    (tmp_path / path).parent.mkdir()
    (tmp_path / path).write_bytes(data)
    libraries[0]["transport"] = {"format": "mzlt/1", **metadata(data), "pieces": [{"file": path, **metadata(data)}]}
    save(tmp_path, libraries)
    slim = {p: p.read_bytes() for p in tmp_path.rglob("*.bin") if p.parent.name != "zstd"}
    assert ci.one_form(tmp_path) == len(data)
    catalog = json.loads((tmp_path / "catalogo.json").read_text(encoding="utf-8"))
    assert ci.valid(tmp_path) and all("transport" not in lib for lib in catalog["libraries"])
    assert {p: p.read_bytes() for p in tmp_path.rglob("*.bin")} == slim
    assert ci.one_form(tmp_path / "missing") == 0


def test_the_release_drops_the_second_form_after_the_cache_and_before_the_manifest():
    text = (Path(__file__).resolve().parents[1] / ".github/workflows/release.yml").read_text(encoding="utf-8")
    steps = ["Save the packages in the cache", "ci_pages_lib.py one-form", "build_site.py --build-json", "Zip of the site"]
    where = [text.index(s) for s in steps]
    assert where == sorted(where)
    pages = (Path(__file__).resolve().parents[1] / ".github/workflows/pages.yml").read_text(encoding="utf-8")
    assert "one-form" not in pages
