"""A PEG missing mass rows can still have all scans. Its warning survives conversion
and an older page rewriting the same session after an unrelated import."""
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def test_cut_end_report_row_and_session():
    subprocess.run(["node", "--input-type=module", "-e", r"""
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const source = file => readFileSync(file, "utf8");
const load = code => import("data:text/javascript;base64," + Buffer.from(code).toString("base64"));
globalThis.window = globalThis;
globalThis.I18N = { t: key => key, fix: String };
const { default: reader, carryLoss } = await load(source("lettori-modulo.js") + "\nexport { carryLoss };");
window.LETTORI_MOD = reader;
const name = "cut.mzML", blob = new Blob();
const report = JSON.stringify({ losses: { read: 7, declared: 7, cause: "warn.file.truncated" } });
carryLoss(blob, { missing: 0, done: 7, report });
reader.note(name, blob);
assert.equal(reader.report.get(name), report);

const lr = source("lr.js");
const { convertedCause, NOTE_KEYS, lossStore } = await load(
    lr.slice(lr.indexOf("function convertedCause"), lr.indexOf("const base =")) +
    "\nexport { convertedCause, NOTE_KEYS, lossStore };");
const cause = reader.causes.get(name) || convertedCause(name);
assert.equal(cause, "warn.file.cutEnd");
const { CONVROWS } = await load(source("conversione.js") + "\nexport { CONVROWS };");
assert.match(CONVROWS.label({ state: "done", scans: 7, missing: 0, note: NOTE_KEYS[cause] }), /conv\.row\.cutEnd/);

const kv = new Map(), missing = new Map([[name, 0]]), causes = new Map([[name, cause]]);
const rpc = async ({ op, key, value }) => {
    if (op === "lr_kv_set") kv.set(key, value);
    return { info: JSON.stringify({ value: kv.get(key) }) };
};
const cut = { size: 501, sha256: "a".repeat(64) };
const files = new Map([[name, cut]]);
const store = lossStore(rpc, missing, causes, files);
const reload = async () => { missing.clear(); causes.clear(); await store.load(new Set()); };
await store.save();
// The previous page only retained known warnings when zero scans were missing.
const old = JSON.parse(kv.get("partial") || "{}");
old["other.mzML"] = [2, "warn.file.truncated"];
const known = ["warn.file.checksum", "warn.file.memberMissing", "warn.file.textCopy"];
kv.set("partial", JSON.stringify(Object.fromEntries(Object.entries(old).filter(([, [n, c]]) => n || known.includes(c)))));
await reload();
assert.equal(missing.get(name), 0);
assert.equal(causes.get(name), cause);
assert.equal(missing.get("other.mzML"), 2);

// An older page replaced the file under the same name and left partialEnd alone.
for (const replacement of [{ ...cut, sha256: "b".repeat(64) }, { ...cut, size: 517 }]) {
    files.set(name, replacement);
    await reload();
    assert.equal(causes.has(name), false);
    assert.equal(missing.has(name), false);
    assert.equal(missing.get("other.mzML"), 2);
}
files.set(name, cut);
await reload();
const whole = new Blob();
carryLoss(whole, { missing: 0, done: 7, report: "{}" });
assert.equal(whole.mzlabReport, undefined);
reader.note(name, whole);
causes.set(name, reader.causes.get(name) || convertedCause(name));
await store.save();
await reload();
assert.equal(causes.has(name), false);
assert.equal(missing.get("other.mzML"), 2);
"""], cwd=WEB, check=True)


def test_cut_end_survives_failed_restore_and_unrelated_upload():
    subprocess.run(["node", "--input-type=module", "-e", r"""
import assert from "node:assert/strict";
import { createLr } from "./lr.js";
globalThis.window = globalThis;
globalThis.CustomEvent ??= class {};
globalThis.dispatchEvent = () => true;
const name = "cut.mzML", cut = { name, size: 501, sha256: "a".repeat(64) };
const cause = "warn.file.cutEnd";
for (const failure of ["lr_index", "lr_entry"]) {
    const kv = new Map([["partialEnd", JSON.stringify({ [name]: [0, cause, cut.size, cut.sha256] })]]);
    let fail = true;
    const rb = { async rpc({ op, key, value, name: file }) {
        if (op === "lr_boot") return { info: JSON.stringify([{ name }]) };
        if (fail && file === name && op === failure) return { error: "temporarily unavailable" };
        if (op === "lr_entry") return { info: JSON.stringify(file === name ? cut : { name: file }) };
        if (op === "lr_index") return { info: JSON.stringify({ missing: file === name ? 0 : 3 }) };
        if (op === "lr_methods") return { info: "[]" };
        if (op === "lr_kv_set") kv.set(key, value);
        return { info: JSON.stringify({ value: kv.get(key) }) };
    } };
    const lr = createLr({ rb });
    await lr.boot(false);
    assert.equal(lr.files.has(name), false);
    assert.equal(lr.causes.has(name), false);
    await lr.handle("POST", "/api/upload?name=new.mzML", { body: new Blob(["x"]) });
    fail = false;
    const restored = createLr({ rb });
    await restored.boot(false);
    assert.equal(restored.missing.get("new.mzML"), 3);
    assert.equal(restored.causes.get(name), cause);
}
"""], cwd=WEB, check=True)
