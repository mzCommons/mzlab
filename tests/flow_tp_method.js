// The method the TP dialog passes on (flow/lazy/flow-button-tp.js, `methodOf` without the DOM): the pump program of the first of three files that has one,
// found among the open files by the name they have in Data; nothing is decided in the page.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const methods = {
  0: { method: { lc: { gradient: [{ t_min: 0, B_pct: 5 }], eluents: [] } } },   // one point: not a program
  2: { method: { lc: { gradient: [{ t_min: 0, B_pct: 80 }, { t_min: 15, B_pct: 0 }], eluents: [{ channel: "B", name: "ACN" }], column: " BEH Amide 1.7 um ", pressure: "dropped" } } },
  4: { method: { lc: { gradient: [], column: "BEH C18" } } },   // a column and no program
  5: { method: { lc: { gradient: [{ t_min: 0, B_pct: 5 }], column: "  " } } },   // a blank column and one point: nothing
  3: { error_key: "err.file.noMethod" },
};
const asked = [];
const ctx = vm.createContext({});
ctx.window = ctx;
ctx.globalThis = ctx;
ctx.FLOW = { inData: n => n.replace(/\.raw$/, ".mzML") };
ctx.E = { files: [{ file: "a.mzML#1" }, { file: "b.mzML", gone: true }, { file: "c.mzML" }, { file: "d.mzML" }, { file: "e.mzML" }, { file: "f.mzML" }] };
ctx.QTOOLS = { guided: { node() {}, chem() {}, button() {} } };
ctx.fetch = async url => { asked.push(url); const k = +url.split("k=")[1]; return { text: async () => JSON.stringify(methods[k] ?? {}) }; };
vm.runInContext(fs.readFileSync(path.resolve(__dirname, "../flow/lazy/flow-button-tp.js"), "utf8"), ctx);
const methodOf = ctx.QTOOLS.guided.methodOf;
(async () => {
  // a.mzML has one point, b.mzML is closed, c.mzML has the program: only its gradient and eluents are passed on
  const got = await methodOf([{ name: "a.raw" }, { name: "b.mzML" }, { name: "c.mzML" }, { name: "d.mzML" }]);
  assert.deepStrictEqual(JSON.parse(JSON.stringify(got)), { lc: { gradient: methods[2].method.lc.gradient, eluents: [{ channel: "B", name: "ACN" }], column: "BEH Amide 1.7 um" } });
  assert.deepStrictEqual(asked, ["api/metodo?k=0", "api/metodo?k=2"]);   // the closed file is not asked; the name on disk is the one in Data
  // no file with a program, or no open file: nothing is passed on
  asked.length = 0;
  assert.strictEqual(await methodOf([{ name: "a.raw" }]), null);
  assert.strictEqual(await methodOf([{ name: "x.mzML" }]), null);
  assert.deepStrictEqual(asked, ["api/metodo?k=0"]);
  // a method that has a column and no program passes the column on; a blank column with one point is nothing
  asked.length = 0;
  const only = await methodOf([{ name: "e.mzML" }]);
  assert.deepStrictEqual(JSON.parse(JSON.stringify(only)), { lc: { gradient: [], eluents: [], column: "BEH C18" } });
  assert.strictEqual(await methodOf([{ name: "f.mzML" }]), null);
  console.log("ok");
})();
