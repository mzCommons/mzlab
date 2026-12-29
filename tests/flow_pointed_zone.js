// The atoms the compound page of Flow draws as "where the molecule changed" (`pointed` of flow/lazy/flow-button-compound.js, without the DOM): only where the engine
// declared a position (#8984). A lone supported class of an uncertain position, or a class with fragments against it, is never drawn as the answer. Exit code 1 on the first failure.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const eq = (a, b) => assert.strictEqual(JSON.stringify(a), JSON.stringify(b));
const w = { QTOOLS: { guided: { node() {}, chem() {} } }, I18N: { t: k => k }, document: { createElement: () => ({ append() {}, setAttribute() {} }) } };
w.window = w;
const ctx = vm.createContext(w);
vm.runInContext(fs.readFileSync(path.resolve(__dirname, "../flow/lazy/flow-button-compound.js"), "utf8"), ctx);
const { pointed } = ctx.QTOOLS.guided.compound.kit;
const cls = (id, status, atoms, against = 0) => ({ id, status, atoms, n_support: 2, n_against: against });
const at = (site, extra = {}) => pointed({ id: 3, ms2: true, ...extra }, { digits: 4, sites: { rows: [{ id: 3, site }] } });
eq(at({ confidence: "site", classes: [cls(1, "supported", [4, 6]), cls(2, "excluded", [1])] }), [4, 6]);
eq(at({ confidence: "region", region: { name: "ring A", atoms: [2, 3, 4] }, classes: [cls(1, "supported", [4]), cls(2, "undistinguished", [3])] }), [2, 3, 4]);
// uncertain: two classes live, none is the answer
eq(at({ confidence: "uncertain", classes: [cls(1, "supported", [4]), cls(2, "supported", [1])] }), []);
eq(at({ confidence: "cannot_say", reasons: ["few_fragments"], classes: [cls(1, "supported", [4])] }), []);
// a supported class with a fragment against it is not a site
eq(at({ confidence: "site", classes: [cls(1, "supported", [4], 1)] }), []);
// no MS2 of its own, low resolution, no row: nothing
eq(at({ confidence: "site", classes: [cls(1, "supported", [4])] }, { ms2: false }), []);
eq(pointed({ id: 3, ms2: true }, { digits: 1, sites: { rows: [{ id: 3, site: { confidence: "site", classes: [cls(1, "supported", [4])] } }] } }), []);
eq(pointed({ id: 9, ms2: true }, { digits: 4, sites: { rows: [] } }), []);
console.log("ok");
