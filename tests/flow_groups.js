// The RT groups of the feature table view (flow/lazy/flow-groups.js without the DOM): rows linked by companion_of form a group (chains and loops end), a row alone has none.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const ctx = vm.createContext({});
ctx.FLOW = {};
ctx.globalThis = ctx;
vm.runInContext(fs.readFileSync(path.resolve(__dirname, "../flow/lazy/flow-groups.js"), "utf8"), ctx);
const F = ctx.FLOW;
assert.strictEqual(F.rtGroups({}), null);
// 1 <- 2 <- 3 (a chain), 4 alone, 5 <-> 6 (a loop), 7 names a row that is not in the table
const g = F.rtGroups({ id: [1, 2, 3, 4, 5, 6, 7], companion_of: [null, 1, 2, null, 6, 5, 99] });
assert.deepStrictEqual([1, 2, 3].map(i => g.get(i)), [1, 1, 1]);
assert.strictEqual(g.has(4), false);
assert.strictEqual(g.get(5), g.get(6));
assert.strictEqual(g.has(7), false);
const cell = F.groupHooks().extraCols[0];
assert.strictEqual(cell.text({ grp: null }), "");
assert.strictEqual(cell.text({ grp: 3, ghead: false }), "↳ G3");
assert.ok(cell.sort({ grp: 2, ghead: true }) < cell.sort({ grp: 2, ghead: false }) && cell.sort({ grp: 2, ghead: false }) < cell.sort({ grp: 3, ghead: true }));
// the formula groups of tptab/1: only groups of two or more rows, each with the times of the table; none without them
assert.strictEqual(F.formulaGroups(null), null);
assert.strictEqual(F.formulaGroups({ times: [0, 30], formula_groups: [{ id: 1, formula: "C8H10N4O4", rows: [5] }] }), null);
const fg = F.formulaGroups({ times: [0, 30], rows: [{ id: 7, series: [0, 4e5] }, { id: 9, series: [0, 5e5] }, { id: 5, series: [0, 1] }], formula_groups: [{ id: 1, formula: "C8H10N4O4", rows: [5] }, { id: 2, formula: "C7H8N4O2", rows: [7, 9], rt: [3.1, 4.8] }] });
assert.strictEqual(fg.length, 1);
assert.deepStrictEqual([fg[0].id, fg[0].rows, fg[0].times, fg[0].series], [2, [7, 9], [0, 30], [0, 9e5]]);
// a member that a file did not measure leaves the sum unknown at that time
assert.deepStrictEqual([...F.formulaGroups({ times: [0, 30], rows: [{ id: 7, series: [0, 4e5], t0_areas: [null] }, { id: 9, series: [1e4, null], t0_areas: [0] }], formula_groups: [{ id: 2, formula: "C7H8N4O2", rows: [7, 9], rt: [3.1, 4.8] }] })[0].series], [null, 1e4, null]);
const fcell = F.formulaHooks().extraCols[0];
assert.strictEqual(fcell.text({ fgrp: null }), "");
assert.strictEqual(fcell.text({ fgrp: 2, fhead: false }), "↳ F2");
assert.ok(fcell.sort({ fgrp: 2, fhead: true }) < fcell.sort({ fgrp: 2, fhead: false }) && fcell.sort({ fgrp: 2, fhead: false }) < fcell.sort({ fgrp: 3, fhead: true }));
console.log("ok");
