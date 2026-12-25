// Runs canon() and isDirty() of mzlab/web/disegno-pulito.js and prints the results as JSON. See tests/test_disegno_pulito.py.
import { canon, isDirty } from "../mzlab/web/disegno-pulito.js";
const a = '{"root":{"nodes":[{"$ref":"mol0"}]},"mol0":{"type":"molecule","atoms":[{"label":"C","location":[0,0,0]}]}}';
const b = '{\n "mol0": {"atoms":[{"location":[0,0,0],"label":"C"}],"type":"molecule"},\n "root":{"nodes":[{"$ref":"mol0"}]}}';
const c = a.replace('"C"', '"O"');
const s = canon(a);
// two atoms and an arrow, with the second atom at `x` and everything moved by `d`
const ket = (d, x = 1) => JSON.stringify({ root: { nodes: [{ $ref: "mol0" }, { type: "arrow", data: { pos: [{ x: 3 + d, y: -1 - d, z: 0 }] } }] }, mol0: { atoms: [{ label: "C", location: [d, -d, 0] }, { label: "O", location: [x + d, -d, 0] }], stereoFlagPosition: { x: 1 + d, y: 1 + d, z: 0 } } });
console.log(JSON.stringify([
  canon(a) === canon(b),            // key order and white space do not matter
  canon(a) === canon(c),            // a different atom does
  canon("not json"),                // never throws
  isDirty(a, null, true),           // empty canvas: nothing to lose
  isDirty(a, null, false),          // drawn, never saved
  isDirty(b, s, false),             // same canvas as the saved one (undo back): clean
  isDirty(c, s, false),             // edited after the save
  isDirty(c, s, true),              // cleared after the save: nothing to lose
  canon('{"x":[1.00000004]}') === canon('{"x":[1.00000011]}'),   // coordinate noise of 1e-7 is not an edit
  canon('{"x":[1.0]}') === canon('{"x":[1.01]}'),               // a real move is
  isDirty('{"x":[-10.618749]}', canon('{"x":[-10.618751]}'), false),   // noise across a rounding edge (-10.6187 / -10.6188, seen after a load): clean
  isDirty('{"x":[1.0]}', canon('{"x":[1.01]}'), false),               // a real move: dirty
  isDirty('{"x":[1.0],"y":1}', canon('{"x":[1.0]}'), false),           // one more key: dirty
  isDirty(ket(4.2), canon(ket(0)), false),                              // the whole drawing moved (Ketcher, when its page is shown): clean
  isDirty(ket(4.2, 1.5), canon(ket(0)), false),                         // moved, and one atom moved on its own: dirty
]));
