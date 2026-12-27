"""Check the first-view matrix offline, across all reader features, without building Rust."""
from collections import Counter
from pathlib import Path
import re
import shutil
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "mzlab/web"
READERS = ROOT / "crates/mzlab-lettori/src"
CORE = ROOT / "crates/mzlab-core/src"


def read(path):
    return path.read_text(encoding="utf-8")


def entry_id(binding):
    """Follow a registry binding to its ReaderEntry, including a module re-export."""
    *parts, symbol = binding.split("::")
    directory = CORE if parts[0] == "mzlab_core" else READERS
    if directory == CORE:
        parts.pop(0)
    module = directory.joinpath(*parts)
    source = read(module / "mod.rs" if (module / "mod.rs").is_file() else module.with_suffix(".rs"))
    alias = re.search(rf"pub use (\w+)::{symbol};", source)
    if alias:
        source = read(module / (alias[1] + ".rs"))
    entry = re.search(rf"\b{symbol}:\s*ReaderEntry\s*=\s*ReaderEntry\s*\{{([^}}]*)\}}", source)
    if not entry or not (identifier := re.search(r'\bid:\s*"([^"]+)"', entry[1])):
        raise AssertionError(f"Check the reader binding for {binding}")
    return identifier[1]


def own_lists():
    """The readers with a list of their own: the rare instruments and the runs without mass spectra."""
    rare = read(READERS / "rare/mod.rs").split("pub static ENTRIES:", 1)[1].split("];", 1)[0]
    traces = read(READERS / "traces/mod.rs").split("pub fn entries()", 1)[1].split("];", 1)[0]
    return ([entry_id("rare::" + path) for path in re.findall(r"(\w+::ENTRY),", rare)]
            + [entry_id(path if other else f"traces::{path}")     # `crate::`: a reader of another folder
               for other, path in re.findall(r"&(crate::)?([\w:]+::ENTRY)\b", traces)])


class ProgressiveReaders(unittest.TestCase):
    def test_registered_readers_have_one_route_each(self):
        lib = read(READERS / "lib.rs")
        bindings = dict(re.findall(r"static (ENTRY_\w+):\s*ReaderEntry\s*=\s*([\w:]+);", lib))
        registry = lib.split("pub fn registry()", 1)[1].split("\n}", 1)[0]
        names = re.findall(r"Some\(\s*&(ENTRY_\w+)\s*\)", registry)
        direct_names = re.findall(r"Some\(\s*&([a-z]\w*(?:::\w+)+)\s*\)", registry)
        self.assertEqual(len(names) + len(direct_names), registry.count("Some("))
        # the open formats and the small ones have their own list, which the registry puts in
        self.assertIn("open_and_small()", registry)
        small = lib.split("fn open_and_small()", 1)[1].split("];", 1)[0].split("&[\n", 1)[1]
        names += re.findall(r"^\s*&(ENTRY_\w+),", small, re.M)
        direct_names += re.findall(r"^\s*&([a-z]\w*(?:::\w+)+),", small, re.M)
        self.assertEqual(len(names) + len(direct_names), registry.count("Some(") + small.count("&"))
        self.assertCountEqual(names, bindings.keys())
        core = read(CORE / "readers.rs").split("pub static LETTORI:", 1)[1].split("];", 1)[0]
        direct = re.findall(r"crate::([\w:]+::ENTRY\w*)", core)
        self.assertTrue(direct)
        self.assertEqual({"mzlab_core::" + path for path in direct},
                         {path for path in bindings.values() if path.startswith("mzlab_core::")})
        ids = [entry_id(path) for path in [bindings[name] for name in names] + direct_names]
        self.assertIn(".chain(rare)", registry)
        self.assertIn(".chain(of_traces())", registry)
        ids += own_lists()
        self.assertTrue(ids)
        self.assertEqual(len(ids), len(set(ids)))
        rows = [line.strip("|").split("|") for line in read(ROOT / "docs/progressive-readers.md").splitlines()
                if line.startswith("| ") and not line.startswith("| Reader ID")]
        families = set(re.findall(r"^\s*(\w+):\s*\{\s*ext:", read(WEB / "lettori-famiglie.js"), re.M))
        self.assertTrue(families)
        self.assertEqual(Counter(row[0].strip() for row in rows), Counter(ids))
        self.assertEqual({row[1].strip() for row in rows}, families | {"native"})
        for row in rows:
            name, family, web, desktop, note, fixture = map(str.strip, row)
            with self.subTest(reader=name):
                self.assertIn(web, {"H", "N", "T", "–"})
                self.assertIn(desktop, {"H", "R", "T", "–"})
                self.assertTrue(note)
                self.assertRegex(fixture, r"^`(?:core/)?[a-z0-9_]+\.rs`$")
                path = fixture.strip("`")
                root = CORE if path.startswith("core/") else READERS.parent / "tests"
                self.assertTrue((root / path.removeprefix("core/")).is_file(), path)
                if family in {"sciex", "waters", "agilent", "bruker", "shimadzu"} or name.startswith("andi"):
                    self.assertEqual((web, desktop), ("N", "R"))
                if name == "mzml-gz":
                    self.assertEqual((web, desktop), ("T", "R"))
                if family == "native":
                    self.assertEqual(web, "–")

    @unittest.skipUnless(shutil.which("node"), "node unavailable")
    def test_table_prefers_survey_scans_and_keeps_ms2_only_data(self):
        subprocess.run(["node", "--input-type=module"], check=True, text=True,
                       input=read(WEB / "idx-aiuti.js") + r"""
import assert from "node:assert/strict";
const trace = levels => earlyTicInputs([new Uint8Array(levels), null,
    new Float64Array([1,1,2]), new Float64Array([3,400,5])]);
assert.deepEqual(trace([1,2,1]), {rt:[1,2], tic:[3,5], y:[3,5]});
assert.deepEqual(trace([2,2,2]), {rt:[1,1,2], tic:[3,400,5], y:[3,400,5]});
assert.equal(earlyTicInputs(null), null);

// Without a positive MS1 maximum, a strong product must never trigger a survey read.
const noSurvey = () => assert.fail("unexpected apex read");
const table = (levels, totals) => [Uint8Array.from(levels), null,
    Float64Array.of(1,1,2), Float64Array.from(totals)];
for (const inputs of [
  table([2,2,2], [5,400,0]),   // no survey
  table([1,2,2], [5,400,0]),   // only one survey
  table([1,2,1], [0,400,0]),   // no positive total
]) {
  assert.deepEqual(earlyTicInputs(inputs, noSurvey), earlyTicInputs(inputs));
}
// A missing packet must not suppress a measured trace.
const positive = table([1,2,1], [1,400,5]);
let row;
assert.deepEqual(earlyTicInputs(positive, k => { row = k; }), earlyTicInputs(positive));
assert.equal(row, 2);
const packet = Uint8Array.of(42).buffer, child = Uint8Array.of(43).buffer;
const tied = earlyTicInputs(table([1,2,1], [5,400,5]), k => {
  assert.equal(k, 0);
  return {buf:packet, child};
});
assert.deepEqual(tied.apex, {rt:1, k:0, buf:packet, child});
""")


if __name__ == "__main__":
    unittest.main()
