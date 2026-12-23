import assert from "node:assert/strict";
import {season, specimen, drawIndex} from "../mzlab/web/leaf-guests.js";

assert.deepEqual(Array.from({length:12}, (_,m) => season(m)), [0,0,1,1,1,2,2,2,3,3,3,0]);
const art = new Set();
for (const [family,count] of [20,20,20,20].entries()) {
  for (let i=0;i<count;i++) {
    const {blade,veins} = specimen(family,i);
    assert.ok(blade && veins && !/NaN|undefined|Infinity/.test(blade+veins));
    art.add(blade+veins);
  }
  let last = -1;
  for (let j=0;j<5;j++) {
    const seen = new Set();
    for (let k=0;k<20;k++) {
      const current = drawIndex(family,last);
      assert.ok(current >= 0 && current < 20 && current !== last);
      seen.add(current);
      last = current;
    }
    assert.equal(seen.size,20);
  }
}
assert.equal(art.size,80);

// Snow crystals: twenty distinct Magono-Lee classes, each with a name, and every one drawn differently.
import {SNOW} from "../mzlab/web/leaf-snow.js";
import {nameOf} from "../mzlab/web/leaf-names.js";
assert.equal(new Set(SNOW).size, 20);
assert.ok(SNOW.every(c => /^(N|C|CP|P|S|R|I|G)\d[a-z]?$/.test(c)));
globalThis.window = {I18N: {t: k => "name of " + k}};
for (const [i, c] of SNOW.entries()) assert.equal(nameOf("snow-" + i), "name of leaf.snow." + c + " · " + c);
assert.equal(nameOf("seed-99"), "");   // an id outside the table has no name
assert.equal(new Set(SNOW.map((_, i) => JSON.stringify(specimen(0, i)))).size, 20);

// Autumn leaves: twenty distinct species, none repeated, each with a scientific name and a common-name key.
import {LEAVES, leafOf} from "../mzlab/web/leaf-leaves.js";
assert.equal(new Set(LEAVES.map(l => l[0])).size, 20);
assert.ok(LEAVES.every(l => /^[A-Z][a-z]+ (× )?[a-z]+$/.test(l[0]) && l[2]));
assert.equal(new Set(LEAVES.map((_, i) => JSON.stringify(leafOf(i)))).size, 20);
for (const [i, l] of LEAVES.entries()) assert.equal(nameOf("leaf-" + i), "name of leaf.tree." + l[2] + " · " + l[0]);

// Spring flowers: twenty distinct species, each drawn differently and named.
import {FLOWERS, flowerOf} from "../mzlab/web/leaf-flowers.js";
assert.equal(new Set(FLOWERS.map(l => l[0])).size, 20);
assert.ok(FLOWERS.every(l => /^[A-Z][a-z]+ (× )?[a-z-]+$/.test(l[0]) && l[2]));
assert.equal(new Set(FLOWERS.map((_, i) => JSON.stringify(flowerOf(i)))).size, 20);
for (const [i, l] of FLOWERS.entries()) assert.equal(nameOf("flower-" + i), "name of leaf.flower." + l[2] + " · " + l[0]);

// Summer fruits and seeds: twenty distinct species, each with a scientific name and a common-name key.
import {SEEDS} from "../mzlab/web/leaf-seeds.js";
assert.equal(new Set(SEEDS.map(s => s[0])).size, 20);
assert.ok(SEEDS.every(s => /^[A-Z][a-z]+ [a-z-]+$/.test(s[0])));
for (const [i, s] of SEEDS.entries()) assert.equal(nameOf("seed-" + i), "name of leaf.seed." + s[2] + " · " + s[0]);
assert.equal(new Set(SEEDS.map((_, i) => JSON.stringify(specimen(2, i)))).size, 20);

// The first paint holds the first specimen of the season (inline script of index.html), so nothing changes when the app starts.
import {readFileSync} from "node:fs";
const html = readFileSync(new URL("../mzlab/web/index.html", import.meta.url), "utf8");
const inline = JSON.parse(/var A=(\[\[.*?\]\]),f=Math\.floor/s.exec(html)[1]);
for (let f = 0; f < 4; f++) {
  const a = specimen(f, 0);
  assert.deepEqual(inline[f], [a.blade, a.veins], "index.html first-paint specimen of family " + f + " is out of date");
}
assert.ok(html.includes('["snow-0","flower-0","seed-0","leaf-0"][f]'));

// Solid bodies: the path reader knows every command the drawings use, and a pile of any season never overlaps, stays inside and reaches the top.
import {points, hull, settle, lane, room, gap} from "../mzlab/web/leaf-solid.js";
let seed = 7;
const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
for (let f = 0; f < 4; f++) {
  const bodies = Array.from({length: 20}, (_, i) => { const a = specimen(f, i); assert.match(a.blade + a.veins, /^[MLHVZQCa\d .,-]+$/); return hull(points(a.blade + a.veins).map(([x, y]) => [x - 36, y - 24]), 1.1); });
  const pile = []; let last = null;
  for (let k = 0; k < 60; k++) {
    const rest = settle(bodies[k % 20], pile, 137, 158, last, random);
    if (!rest) continue;
    for (const b of pile) assert.ok(gap(rest.poly, b, 0) > -.01 || gap(b, rest.poly, 0) > -.01 || gap(rest.poly, b, 1) > -.01 || gap(b, rest.poly, 1) > -.01, "two bodies overlap");
    for (const [x, y] of rest.poly) assert.ok(Math.abs(x) <= 137.01 && y <= .01 && y >= -158.01, "a body leaves the box");
    // it touches something: a hair lower and it would be in the floor or in another one
    assert.ok(Math.max(...rest.poly.map(p => p[1])) > -.01 || pile.some(b => gap(rest.poly, b, 0) < .02), "a body hangs in the air");
    const way = lane(rest.poly, pile, 137, 160);
    for (let up = 0; up < 150; up += 3) {
      const [l, r] = room(way, up);
      assert.ok(l <= 0 && r >= 0);
      for (const dx of [l, r]) for (const b of pile) { const at = rest.poly.map(([x, y]) => [x + dx * .98, y - up - .1]); assert.ok([gap(at, b, 0), gap(b, at, 0), gap(at, b, 1), gap(b, at, 1)].some(g => g > -.6), "the way down crosses a body"); }
    }
    pile.push(rest.poly); last = rest.x;
  }
  assert.ok(pile.length >= 12 && Math.min(...pile.flat().map(p => p[1])) < -125, "the pile grows up to the top: " + pile.length);
}
