"""A loose file whose name is already in the list enters under a free name (clashRename, upload-helpers.js), instead of replacing that row."""
import json
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"


def run_node(code: str):
    src = json.dumps(str(WEB / "upload-helpers.js"))
    cart = json.dumps(str(WEB / "cartella-carica.js"))
    prog = f"""
    const fs = require('fs');
    global.I18N = {{ t: (k, p) => k + ':' + p.from + '>' + p.to }};
    global.CartCarica = require({cart});
    global.plainName = require({json.dumps(str(WEB / "conversione.js"))}).plainName;
    global.window = {{}};
    global.ST = {{ files: [{{ name: 'Q.mzML' }}, {{ name: 'q_2.mzML' }}] }};
    const f = (n, extra) => Object.assign(new File([], n, {{}}), extra || {{}});
    eval(fs.readFileSync({src}, 'utf8') + '; global.clashRename = clashRename; global.dropDups = dropDups; global.givenRows = givenRows; global.openFormats = openFormats;');
    {code}
    """
    r = subprocess.run(["node", "-e", prog], capture_output=True, text=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_a_name_in_use_takes_the_next_free_name_and_says_so():
    got = run_node("""
      const rep = { notes: [] };
      const out = clashRename([f('Q.mzML'), f('Z.mzML'), f('Z.mzML'), f('x#1.mzML'), f('A.wiff'), f('B.mzML.gz'), f('C.mzdata.xml'), f('C.mzdata.xml')], rep);
      console.log(JSON.stringify({ names: out.map(x => x.name), notes: rep.notes }));""")
    assert got["names"] == ["Q_3.mzML", "Z.mzML", "Z_2.mzML", "x#1.mzML", "A.wiff", "B.mzML.gz", "C.mzdata.xml", "C_2.mzdata.xml"]
    assert got["notes"] == ["load.note.nameClash:Q.mzML>Q_3.mzML", "load.note.nameClash:Z.mzML>Z_2.mzML", "load.note.nameClash:C.mzdata.xml>C_2.mzdata.xml"]


def test_a_file_read_only_in_part_is_no_duplicate_and_says_why_it_has_a_new_name():
    """Opened while it was being copied: the copy may have its final size from the start, so size and name say nothing (upload-helpers.js readInPart)."""
    got = run_node("""
      const gave = [], notes = [];
      Object.assign(global, { window: { MZLAB_LR: { missing: new Map([['Q.mzML', 9], ['R.mzML', 0], ['S.raw', 4]]) } }, INFLIGHT: new Set(), fkey: x => x.name, GORD: { full: 0 }, renderFiles: () => {},
        OPENNOW: { isOpen: () => true, coming: () => false, tick: () => {} }, document: { querySelectorAll: () => [], querySelector: () => null } });
      ST.files = ['Q.mzML', 'R.mzML', 'S.raw'].map(name => ({ name, size: 0, kind: 'full' })); CartCarica.note = m => notes.push(m); global.$ = () => null;
      const rep = { notes: [] }, out = clashRename(dropDups([f('Q.mzML'), f('R.mzML'), f('S.raw')]), rep);
      console.log(JSON.stringify({ names: out.map(x => x.name), notes: rep.notes, dups: notes.length })); process.exit(0);""")
    assert got == {"names": ["Q_2.mzML"], "notes": ["load.note.partAgain:Q.mzML>Q_2.mzML"], "dups": 1}


def test_a_file_whose_name_was_cleaned_is_known_when_it_is_given_again():
    """The row has the name the list can hold (`a_1.mzML`), the file on the disk its own (`a:1.mzML`)."""
    got = run_node("""
      const told = [];
      Object.assign(global, { INFLIGHT: new Set(), fkey: x => x.name, GORD: { full: 0 }, OPENNOW: { isOpen: () => true, coming: () => false }, document: { querySelectorAll: () => [] }, $: () => null });
      ST.files = [{ name: 'a_1.mzML', size: 0, kind: 'full' }]; CartCarica.note = m => told.push(m);
      const out = dropDups([f('a:1.mzML'), f(' a_1.mzML'), f('a:2.mzML')]);
      console.log(JSON.stringify({ names: out.map(x => x.name), told: told.length })); process.exit(0);""")
    assert got == {"names": ["a:2.mzML"], "told": 1}


def test_a_file_given_again_is_told_by_its_bytes_not_by_its_name_and_size():
    """`lr_same` compares a given file with the index of a row: the same bytes under another list name are that row, other bytes under the same name are not."""
    got = run_node("""
      const asked = [], sized = (n, tag) => { const x = f(n); Object.defineProperty(x, 'size', { value: 70 }); x.tag = tag; return x; };
      const made = { 'S.mzML': 'one', 'S (day2).mzML': 'two', 'S_2.mzML': 'three', 'Sa.mzML': 'four', 'T.mzML': 'five' };
      ST.files = Object.keys(made).map(name => ({ name, size: 70, kind: 'full' }));
      window.MZLAB_RUST = { rpc: async m => { asked.push(m.name); if (m.blob.tag === 'five') throw new Error('no index'); return { info: JSON.stringify({ same: made[m.name] === m.blob.tag }) }; } };
      Object.assign(global, { INFLIGHT: new Set(), fkey: x => x.name + x.tag, GORD: { full: 0 }, OPENNOW: { isOpen: () => true, coming: () => false }, document: { querySelectorAll: () => [] }, $: () => null }); CartCarica.note = () => {};
      (async () => {
        const given = [sized('S.mzML', 'one'), sized('S.mzML', 'two'), sized('S.mzML', 'three'), sized('S.mzML', 'four'), sized('T.mzML', 'five'), sized('U.mzML', 'one'), sized('S.dam', 'one')];
        const known = await givenRows(given), names = CartCarica.uniqueNames(given, ST.files.map(x => x.name), known).map(x => x.name);
        console.log(JSON.stringify({ known: given.map(x => known.has(x) ? known.get(x) : 0), names, asked: asked.length, left: dropDups(given, known).map(x => x.name + ':' + x.tag) })); process.exit(0);
      })();""")
    assert got["known"] == ["S.mzML", "S (day2).mzML", "S_2.mzML", None, 0, 0, 0]
    assert got["names"][:3] == ["S.mzML"] * 3      # a row already: dropDups says so
    assert got["left"] == ["S.mzML:four", "U.mzML:one", "S.dam:one"]


def test_native_files_and_free_names_pass_through_untouched():
    got = run_node("""
      const rep = { notes: [] };
      const a = f('Q.mzML', { mzlabNat: true }), b = f('New.mzML');
      const out = clashRename([a, b], rep);
      console.log(JSON.stringify({ same: out[0] === a && out[1] === b, notes: rep.notes }));""")
    assert got == {"same": True, "notes": []}


def test_a_renamed_file_of_the_desktop_app_keeps_its_number_and_its_size():
    """The app gives a stub without bytes: its number on the disk is in `type`, the size is set apart (desktop-shim.js)."""
    got = run_node("""
      const a = new File([], 'Q.mzML', { type: 'mzlab/7' }); Object.defineProperty(a, 'size', { value: 4096 });
      const [b] = clashRename([a], { notes: [] });
      console.log(JSON.stringify([b.name, b.type, b.size]));""")
    assert got == ["Q_3.mzML", "mzlab/7", 4096]


def test_an_open_format_under_the_name_of_a_vendor_takes_the_name_of_what_it_holds():
    """The CLI and the app read such a file by its content (`renamed.rs` of mzlab-lettori, tests/text_copy.rs): the same new name, so the same mzML."""
    got = run_node("""
      const g = (n, t) => new File([t], n);
      openFormats([g('a.raw', '<?xml version="1.0"?>\\n<mzXML>'), g('b.lcd', '<indexedmzML>'), g('c.raw', 'CDF\\x01'), g('d', '<mzML>'), g('e.nc', 'CDF\\x02'),
        g('f.mzXML', '<mzXML>'), g('g.raw', 'Finnigan'), g('h.cdf', '<mzXML>'), g('i.mzML', '<mzXML>'), g('j.k.d', 'CDF\\x02'), g('l.RAW', 'PENX\\0'), g('m.txt', 'PENX\\0'), g('s.raw', 'SOFH\\r\\n'), g('t.RAW', 'SOFH\\r\\n'),
        g('n.raw', 'PK\\x03\\x04'), g('o.D', 'PK\\x03\\x04'), g('p.wiff', 'PK\\x03\\x04'), g('q.dx', 'PK\\x03\\x04'), g('r.mzpeak', 'PK\\x03\\x04')]).then(out =>
        console.log(JSON.stringify(out.map(x => [x.name, x.mzlabFrom || '']))));""")
    assert got == [["a.mzXML", "a.raw"], ["b.mzML", "b.lcd"], ["c.CDF", "c.raw"], ["d.mzML", "d"], ["e.nc", ""],
                   ["f.mzXML", ""], ["g.raw", ""], ["h.mzXML", "h.cdf"], ["i.mzML", ""], ["j.k.CDF", "j.k.d"], ["l.penx", ""], ["m.txt", ""], ["s.trift", ""], ["t.TRIFT", ""],
                   ["n.zip", "n.raw"], ["o.zip", "o.D"], ["p.zip", "p.wiff"], ["q.dx", ""], ["r.mzpeak", ""]]   # an archive goes on as a .zip, unless its format is one


def test_the_data_file_of_a_bruker_run_alone_is_the_run_with_its_name():
    """Its first bytes decide, as in `renamed.rs`; a file of the disk in the app has none here, so there the extension does and the native side checks."""
    got = run_node("""
      const g = (n, b, o) => new File([new Uint8Array(b)], n, o), yep = [89, 101, 108, 108, 111, 112, 49], baf = [0, 0, 0, 0, 9, 0, 160, 191, 1];
      global.AgilentD = { toMzml: async runs => runs.map(r => ({ name: r.name, root: r.root, of: Object.keys(r.files) + ":" + Object.values(r.files)[0].name })) };
      const c = CartCarica.setDir(g('S.3.baf', baf), 'lab/');
      openFormats([g('S1.yep', yep), g('S2.BAF', baf), c, g('no.yep', baf), g('app.yep', [], { type: 'application/x-mzlab-file;id=4' })]).then(out =>
        console.log(JSON.stringify(out.map(x => [x.name, x.root || '', x.of || '']))));""")
    assert got == [["S1.d", "S1.d/", "yep:S1.yep"], ["S2.d", "S2.d/", "baf:S2.BAF"], ["S.3.d", "lab/S.3.d/", "baf:S.3.baf"], ["no.yep", "", ""], ["app.d", "app.d/", "yep:app.yep"]]
