// The two calls the page makes for table.compare / table.kinetic_class with an index port: `flow_row_noise` of the hr .wasm over the .mzidx files (read by offset), then the step
// itself with the text as the parameter `row_noise`. argv: hr package dir, flowtab package dir, kind, params JSON, table path, samples path or "-", NAME=INDEXPATH...
const fs = require('fs');
const [hrDir, stepDir, kind, params, tablePath, samplesPath, ...files] = process.argv.slice(2);
const hr = require(hrDir + '/mzlab_feat_wasm.js'), step = require(stepDir + '/mzlab_feat_wasm.js');
const idx = files.map(f => fs.readFileSync(f.slice(f.indexOf('=') + 1)));
const read = (k, off, len) => new Uint8Array(idx[k].subarray(off, off + len));
const table = fs.readFileSync(tablePath), samples = samplesPath === '-' ? new Uint8Array(0) : fs.readFileSync(samplesPath);
const name = require('path').basename(tablePath);      // the file name on Windows too (backslashes)
try {
  const noise = hr.flow_row_noise(kind, params, name, table, samples, JSON.stringify(files.map(f => f.slice(0, f.indexOf('=')))), read, Float64Array.from(idx.map(b => b.length)));
  const p = noise ? { ...JSON.parse(params), row_noise: noise } : JSON.parse(params);
  process.stdout.write((kind === 'kinetic_class' ? step.flow_kinetic_class : step.flow_compare)(JSON.stringify(p), name, table, samples));
} catch (e) { process.stdout.write('ERROR ' + String(e)); }
