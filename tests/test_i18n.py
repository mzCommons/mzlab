"""Interface texts (English only): the engine mzlab/web/i18n.js (run with node), the catalogs and the rules of tools/controlla_i18n.py."""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
JS = ROOT / "mzlab" / "web" / "i18n.js"
needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def node(code: str):
    out = subprocess.run(["node", "-e", f"const I=require({str(JS)!r});" + code], check=True, capture_output=True, text=True, encoding="utf-8").stdout
    return json.loads(out)


@needs_node
def test_the_language_is_always_english_and_other_catalogs_or_stored_choices_are_ignored():
    r = node("""I.add('it', {only: 'solo italiano'});
    console.log(JSON.stringify([I.lang, [...I.LANGS], typeof I.set, typeof I.detect, I.t('only'), [...I.missing]]))""")
    assert r == ["en", ["en"], "undefined", "undefined", "only", ["only"]]


@needs_node
def test_a_language_stored_by_an_older_version_is_ignored_silently():
    # mzlab.lang = "it" in localStorage and ?lang=it in the address: the page still starts in English, with no error
    out = subprocess.run(["node", "-e", "globalThis.localStorage = { getItem: k => (k === 'mzlab.lang' ? 'it' : null), setItem() {} };"
                          "globalThis.location = { search: '?lang=it' }; const I = require(" + json.dumps(str(JS)) + ");"
                          "I.add('en', {k: 'Hello'}); console.log(JSON.stringify([I.lang, I.t('k')]))"], check=True, capture_output=True, text=True, encoding="utf-8").stdout
    assert json.loads(out) == ["en", "Hello"]


@needs_node
def test_messages_placeholders_numbers_and_plurals():
    r = node("""I.add('it', {a: 'Ciao {name}', n: '{n, plural, =0 {nessun file} one {# file} other {# file}}', q: '{x, number} m/z'});
    I.add('en', {a: 'Hello {name}', n: '{n, plural, =0 {no files} one {# file} other {# files}}', q: '{x, number} m/z'});
    const f = I.format;
    console.log(JSON.stringify([f('Hello {name}', {name: 'Ada'}, 'en'), f('{n, plural, one {# file} other {# files}}', {n: 1}, 'en'),
      f('{n, plural, one {# file} other {# files}}', {n: 3}, 'en'), f('{n, plural, =0 {no files} one {# file} other {# files}}', {n: 0}, 'en'),
      f('{x, number}', {x: 12345.5}, 'en'), f('{missing}', {}, 'en'),
      f('{n, plural, one {{n} of {name}} other {{n} of {name}}}', {n: 2, name: 'x'}, 'en'),
      I.t('a', {name: 'Ada'}) === 'Hello Ada', I.t('no.such.key'), I.num(3.14159, 2), I.num(5), I.num(null)]))""")
    assert r == ["Hello Ada", "1 file", "3 files", "no files", "12345.5", "{missing}", "2 of x", True, "no.such.key", "3.14", "5", ""]


@needs_node
def test_number_formats_are_built_once_per_decimals():
    # the progress rows of a loading format thousands of numbers: one Intl.NumberFormat per number of decimals, the same text as a fresh one
    r = node("""const N = Intl.NumberFormat; let made = 0; Intl.NumberFormat = function (...a) { made++; return new N(...a); };
    const out = []; for (let i = 0; i < 500; i++) out.push(I.fix(i / 7, 1), I.fix(i * 1000.5, 0), I.format('{x, number}', {x: i / 3}, 'en'));
    const ref = [1, 2].map(d => new N('en-US', {useGrouping: false, minimumFractionDigits: d, maximumFractionDigits: d}).format(1234.5678));
    console.log(JSON.stringify([made, out.slice(0, 3), out.length, I.fix(1234.5678, 1), I.fix(1234.5678, 2), ref]))""")
    assert r[0] == 3 and r[1] == ["0.0", "0", "0"] and r[2] == 1500 and r[3:5] == r[5]

@needs_node
def test_until_the_rest_of_the_catalog_runs_a_key_gives_empty_text_never_the_key():
    # the site's first part names the rest (awaitRest); a key of the rest asked before it gives "" and is noted in `late`; static elements keep
    # their text and are filled by done()
    r = node("""I.add('en', {'p.first': 'first'}); I.awaitRest('lang/en-rest.js'); const err = console.error; const said = []; console.error = m => said.push(m);
      const mk = k => { const a = {'data-i18n': k}; return { textContent: 'page text', isConnected: true, getAttribute: n => (n in a ? a[n] : null) }; };
      const els = [mk('p.first'), mk('p.later')], root = { querySelectorAll: () => els };
      const before = [I.rest, I.t('p.first'), I.t('p.later'), I.t('p.later'), [...I.late], said.length];
      I.apply(root); const held = els.map(e => e.textContent);
      I.add('en', {'p.later': 'later'}); I.done(); console.error = err;
      console.log(JSON.stringify([before, held, els.map(e => e.textContent), I.rest, I.t('p.later')]))""")
    assert r == [["lang/en-rest.js", "first", "", "", ["p.later"], 1], ["first", "page text"], ["first", "later"], "", "later"]


def test_the_checker_passes_on_the_repository():
    p = subprocess.run([sys.executable, str(ROOT / "tools" / "controlla_i18n.py")], capture_output=True, text=True, encoding="utf-8")
    assert p.returncode == 0, p.stdout + p.stderr


def test_the_checker_catches_what_it_promises():
    sys.path.insert(0, str(ROOT / "tools"))
    import controlla_i18n as c
    assert c.icu_signature("{n, plural, one {# file} other {# files}} da {name}")[0] == [("n", "plural"), ("name", "plain")]
    assert c.icu_signature("{n, plural, one {a} other {b}}")[1] == ["one", "other"]
    with pytest.raises(ValueError):
        c.icu_signature("{n")
    assert c.italian_in("Carica i file") and not c.italian_in("Load the files")
    assert c.has_form("The Precursor ion", ["precursor ion"]) and c.has_form("precursors", ["precursor"]) and not c.has_form("precursory", ["precursor"])
    strings = list(c.js_strings('const a = "x"; // "no"\n/* "no" */ const b = `y`;'))
    assert [s for _, s in strings] == ["x", "y"]


def test_user_error_to_json():
    sys.path.insert(0, str(ROOT))
    from mzlab.i18n import UserError
    e = UserError("err.file.notMzml", {"name": "a.raw"}, "not an mzML file")
    assert e.to_json() == {"error": "not an mzML file", "error_key": "err.file.notMzml", "params": {"name": "a.raw"}}


def test_api_answers_with_keys():
    """A UserError reaches the page as error_key + params; the old HR_MIX marker and the Italian error texts are gone."""
    sys.path.insert(0, str(ROOT))
    import json
    from mzlab.api import dispatch
    from mzlab.app import App
    app = App(None)
    code, _, body, _ = dispatch(app, "GET", "/api/chrom", {"k": "0"})
    assert code == 500 or code == 400
    j = json.loads(body)
    assert j["error_key"] == "err.session.noSuchFile" and "params" in j


@needs_node
def test_numbers_always_use_the_point():
    r = node("""I.add('en', {k: '{x, number} · {n, plural, other {# file}}'});
    console.log(JSON.stringify([I.fix(1234.5, 2), I.fix(0.5, 1), I.t('k', {x: 1234567.25, n: 12345.5})]))""")
    assert r == ["1234.50", "0.5", "1234567.25 · 12345.5 file"]


@needs_node
def test_app_name_fills_in_without_parameters():
    """{app} comes from window.APP_NAME (appname.js) even when the caller passes no parameters; an explicit parameter still wins."""
    r = node("globalThis.APP_NAME='NameTest'; I.add('en', {'k.a': '{app} is free', 'k.b': '{app} and {n}'});"
             "console.log(JSON.stringify([I.t('k.a'), I.t('k.a', {}), I.t('k.b', {n: 2}), I.t('k.a', {app: 'Other'})]))")
    assert r == ["NameTest is free", "NameTest is free", "NameTest and 2", "Other is free"]


def test_menu_labels_have_no_articles():
    """House style: menu labels are short imperatives without articles or demonstratives (docs/agenti/languages.md)."""
    sys.path.insert(0, str(ROOT / "tools"))
    import controlla_menu as c
    cat = {"ctx.resetZoom": "Reset the zoom", "ctx.annotate.point": "Annotate this point…", "ctx.chrom.etpk": "Peak labels",
           "cmd.maplock.name": "Lock sight", "cmd.hdr.name": "Header of the scan", "ctx.spec.xic.aria": "Extract the XIC of m/z {mz}",
           "ctx.map.xic": "Extract XIC of m/z {mz}...", "int.menu.del": "Delete a peak"}
    errs: list = []
    c.check_menu_labels(cat, errs)
    flagged = {e.split(": ")[1] for e in errs}
    # the aria name of a menu entry follows the label style too; cmd.hdr.name is allow-listed
    assert flagged == {"ctx.resetZoom", "ctx.annotate.point", "int.menu.del", "ctx.spec.xic.aria"}, errs
    assert all(k in c.MENU_ARTICLE_OK and c.MENU_ARTICLE_OK[k] for k in c.MENU_ARTICLE_OK)   # every exception has a reason


def test_flow_buttons_have_no_articles():
    """The Flow writes its button texts as literals: the same style, read from the scripts (docs/agenti/languages.md)."""
    sys.path.insert(0, str(ROOT / "tools"))
    import controlla_menu as c
    src = r"""
      // btn("x", "Close the comment") is not code
      const note = "btn('x', 'Close the string')", re = /"/g;
      host.append(F.btn("x", "Close the results", () => { say.textContent = "The results are closed."; }, "Close"),
        btn("run", `Run the plan of ${inst.id}`, go, "Run on this computer"), act("ok", "Accept proposal", "A", accept, "Accept"),
        el("button", { type: "button", class: "fl-b", "aria-label": `Add a step after ${node.title}`, title: "Add a step after this one", onclick: () => add(el("p", { text: "A sentence." })) }, icon("plus")),
        el("button", { type: "button", text: on ? "Hide the list" : "Show list" }), el("button", { type: "button" }, "Take the drawing"),
        el("button", { type: "button" }, el("span", { text: "Show an example" })), el("p", { text: "Not a button." }),
        F.btn("ok", T("flow.x.aria", { id }), split, T("flow.x.label")), F.btn("chat", T("flow.x.long"), open, "Assistant"));
      pause.setAttribute("aria-label", held ? "Resume: start the waiting jobs" : "Pause: stop starting new jobs");
      F.menu(b, [{ label: "Open a plan", run: open }, { label: "Download plan", line: "As a file", run() { save(); } }]);
      card("Proposed plan", lines, [{ label: "Allow this action", name: "Allow", icon: "ok" }]);
      const column = { id: "rt", label: "Time of the peak" };
    """
    cat = {"flow.x.aria": "Add a node of {id}", "flow.x.label": "One list per polarity", "flow.x.long": "Try the assistant " + "x" * 80}
    errs: list = []
    c.check_flow_buttons(cat, errs, {"flow/lazy/x.js": src})
    flagged = {e.split("«")[2].split("»")[0] for e in errs}
    assert flagged == {"Close the results", "Run the plan of  ", "Add a step after  ", "Hide the list", "Take the drawing", "Show an example",
                       "Add a node of {id}", "Resume: start the waiting jobs", "Open a plan", "Allow this action"}, errs
    assert all("flow/lazy/x.js" in e for e in errs) and any(": flow.x.aria: " in e for e in errs)
    assert all(why for why in c.FLOW_ARTICLE_OK.values())


def test_flow_buttons_of_the_repository_are_read():
    """The check reads the real scripts: a renamed helper or a moved folder would empty it without a sign."""
    sys.path.insert(0, str(ROOT / "tools"))
    import controlla_i18n
    import controlla_menu as c
    texts = {t for p in sorted((ROOT / "flow").rglob("*.js")) for t in c.flow_button_texts(p.read_text(encoding="utf-8"))}
    assert {"Close results", "Take drawing", "Take roles, times and data of files open in Data", "Run on this computer", "Download plan",
            "Resume: start waiting jobs", "key:flow.union.split.aria"} <= texts, sorted(texts)[:40]
    errs: list = []
    c.check_flow_buttons(controlla_i18n.load_catalog("en"), errs)
    assert not errs, errs


def test_flow_button_names_start_with_their_text():
    """WCAG 2.5.3 Label in Name (docs/agenti/accessibility.md): a Flow button that shows a text and has an aria-label starts the name with it."""
    sys.path.insert(0, str(ROOT / "tools"))
    import controlla_menu as c
    src = r"""
      F.btn = (icon, name, fn, text) => F.el("button", { title: name, "aria-label": name, onclick: fn }, F.icon(icon), text ? F.el("span", { text }) : null);
      const tb = (name, text, fn) => F.el("button", { title: name, "aria-label": F.ariaName(name, text), onclick: fn, text });
      el("button", { type: "button", "aria-label": "Add data files from computer" }, F.icon("plus"), el("span", { text: "Add files" }));
      el("button", { type: "button", "aria-label": "Mark as final table: x" }, el("span", { text: "Mark as final" }));
      el("button", { type: "button", "aria-label": T("flow.x.tip"), text: T("flow.x.short") });
      el("button", { type: "button", "aria-label": "More", text: "⋯" }); el("button", { type: "button", "aria-label": `Remove ${f}` }, F.icon("x", 12));
      el("button", { type: "button", "aria-label": "Download in-silico package (3 MB)", text: "Download (3 MB)" });
    """
    errs: list = []
    c.check_flow_label_in_name({"flow.x.tip": "Save traces of every row", "flow.x.short": "Phone traces"}, errs, {"flow/lazy/x.js": src})
    assert len(errs) == 3 and all("flow/lazy/x.js:" in e for e in errs), errs
    assert "x.js:2:" in errs[0] and "F.ariaName" in errs[0], errs                     # a name known at run time: the helper decides
    assert "«Add data files from computer» does not start with «Add files»" in errs[1] and "«Save traces of every row»" in errs[2], errs
    assert c.label_words("Download (3 MB) now") == ["download", "now"]
    errs = []
    import controlla_i18n
    c.check_flow_label_in_name(controlla_i18n.load_catalog("en"), errs)
    assert not errs, errs


def test_menu_label_key_families_are_recognised():
    sys.path.insert(0, str(ROOT / "tools"))
    import controlla_i18n
    import controlla_menu as c
    cat = controlla_i18n.load_catalog("en")
    keys = c.menu_keys(cat)
    for k in ("ctx.resetZoom", "ctx.chrom.xic", "int.menu.zoomSel", "ibk.menu.sub", "files.ctx.removeAll", "cmd.xic.name"):
        assert k in keys, k
    assert not any(k.endswith(".prompt") for k in keys)
    assert all(k.startswith("ctx.") or k in c.BUTTON_KEYS for k in keys if k.endswith(".aria"))     # menu-entry and button names only
    assert {"settings.close", "tour.invite.yes", "ctx.spec.copy.aria"} <= keys
    assert cat["ctx.resetZoom"] == "Reset zoom" and cat["int.menu.zoomSel"] == "Zoom to interval"      # the owner's examples


def test_an_error_shows_an_mz_with_four_decimals_and_keeps_the_full_value():
    code = """const p = { mz: 321.123456789012 }, k = 'err.flow.link.parent', e = I18N.err({ error_key: k, params: p });
      console.log(JSON.stringify([I18N.t(k, p), e.message, p.mz, e.params.mz, I18N.t(k, { mz: '88.5' }), I18N.t('flow.tp.group.planned', { mz: '321.12345', adduct: 'x' })]));"""
    out = json.loads(subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8").stdout)
    assert "m/z 321.1235:" in out[0] and out[1] == out[0], out
    assert out[2:4] == [321.123456789012] * 2, "the record keeps every digit"
    assert "m/z 88.5:" in out[4] and "321.12345" in out[5], "a short m/z and the other texts stay as they are"
