"""The user documentation (docs/manual/, tools/build_manual.py): it builds with no problem, every page is reachable from the sidebar,
the pages carry no inline script and no word the public documentation never uses, and the site links to it."""
import re
import sys
import warnings
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_manual  # noqa: E402
import manual_md  # noqa: E402
import manual_search  # noqa: E402

INDEX_MAX = 150_000       # bytes of search-data.js
INDEX_TOLERANCE = 1.05    # up to 5% over the limit is only a warning (owner rule, 14 Dec 2026)


def test_sources_are_clean():
    assert build_manual.build(None) == []


def test_build_writes_every_page(tmp_path):
    out = tmp_path / "docs"
    assert build_manual.build(out) == []
    order = [p for _, pages in build_manual.summary() for _, p in pages]
    for p in order:
        page = (out / (p[:-3] + ".html")).read_text(encoding="utf-8")
        assert not re.search(r"<script(?![^>]*\bsrc=)", page), p   # only the two files of the search, never inline code
        assert "script-src 'self'" in page and "connect-src" not in page, p
        for href in re.findall(r'href="([^"]+)"', page):
            if href.startswith(("http", "#")) or href.endswith("app-icon.svg"):
                continue
            target = (out / p).parent / href.split("#")[0]
            assert target.resolve().is_file(), f"{p}: {href}"
        for src in re.findall(r'src="([^"]+)"', page):
            assert ((out / p).parent / src).resolve().is_file(), f"{p}: {src}"
    assert (out / "index.html").is_file() and (out / "manual.css").is_file()
    assert (out / "search.js").is_file() and (out / "search-data.js").is_file()


def test_search_index(tmp_path):
    """Every page is in the index, every entry points at a real anchor, the index stays small."""
    out = tmp_path / "docs"
    assert build_manual.build(out) == []
    data = (out / "search-data.js").read_text(encoding="utf-8")
    size = len(data.encode())
    assert data.startswith("window.MZ_DOCS=[") and size <= INDEX_MAX * INDEX_TOLERANCE, f"search index is {size} bytes (limit {INDEX_MAX})"
    if size >= INDEX_MAX:
        warnings.warn(f"search index is {size} bytes, over {INDEX_MAX}: trim it in the next change")
    entries = manual_search.read_js(data)
    order = [p[:-3] + ".html" for _, pages in build_manual.summary() for _, p in pages]
    assert {e[0] for e in entries} == set(order)
    for url, hid, title, head, text in entries:
        assert title and head
        if hid:
            assert f'id="{hid}"' in (out / url).read_text(encoding="utf-8"), (url, hid)
        assert not re.search(r"[`*|]|\]\(", text), (url, hid)   # no Markdown marks left in the text


def test_search_index_writes_a_page_once():
    e = manual_search.sections("a/b.md", "# T\n\nOne.\n\n## Part\n\nTwo.\n") + manual_search.sections("c.md", "# T\n\nThree.\n")
    data = manual_search.data_js(e)
    assert data.count("a/b.html") == 1 and manual_search.read_js(data) == e


def test_search_plain_text():
    e = manual_search.sections("a/b.md", "# T\n\nSee [the map](map.md) and `code`.\n\n## Part one\n\n| a | b |\n|---|---|\n| x | y |\n\n```\n# not a heading\n```\n")
    assert e[0] == ["a/b.html", "", "T", "T", "See the map and code."]
    assert e[1][:4] == ["a/b.html", "part-one", "T", "Part one"] and "x y" in e[1][4] and "# not a heading" in e[1][4]


def test_search_leaves_out_what_every_command_repeats():
    src = "# `x`\n\nAll of x. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.\n\n## `x y`\n\nDraw a line.\n\n| Flag | Type | Meaning |\n|---|---|---|\n| `--deep` | bool | whole tree |\n| `--out` | path | output file |\n\nExit codes: 0 (ok), 1 (data error; partial output), 2 (usage).\n\nSee also: `x z`.\n"
    assert manual_search.sections("cli/ref-x.md", src)[1][4] == "Draw a line. --deep bool whole tree See also: x z."
    assert manual_search.sections("cli/ref-x.md", src)[0][4] == "All of x."
    assert "Exit codes: 0 (ok)" in manual_search.sections("cli/index.md", src)[1][4]      # a written page keeps its text


def test_forbidden_words_are_caught():
    assert build_manual.check_words("x.md", "Open the mzFlow tab")
    assert build_manual.check_words("x.md", "it is better than the others")
    assert not build_manual.check_words("x.md", "a workflow with the flow rate of the pump")
    assert not build_manual.check_words("x.md", "the Flow view runs a chain of steps")   # shown in the main menu since #6307


def test_markdown_subset():
    title, body, heads, links = manual_md.render("# T\n\n## A b\n\nSee [x](y.md#a-b) and `<b>`.\n\n- one\n  more\n- two\n")
    assert title == "T" and heads == [(2, "a-b", "A b")] and links == ["y.md#a-b"]
    assert '<a href="y.html#a-b">x</a>' in body and "<code>&lt;b&gt;</code>" in body
    assert "<ul><li>one more</li><li>two</li></ul>" in body


def test_a_bar_inside_a_table_cell_does_not_open_a_column():
    body = manual_md.render("# T\n\n| Flag | Type | Meaning |\n|---|---|---|\n| `--format` | csv\\|json | `a\\|b` |\n")[1]
    assert "<td>csv|json</td><td><code>a|b</code></td></tr>" in body, body
    for page in sorted((ROOT / "docs/manual").rglob("*.md")):
        for table in re.findall(r"<table>.*?</table>", manual_md.render(page.read_text(encoding="utf-8"))[1], re.S):
            widths = {len(re.findall(r"<t[hd]>", row)) for row in table.split("<tr>")[1:]}
            assert len(widths) == 1, f"{page.name}: rows of {widths} cells in one table"


def test_site_links_to_the_documentation():
    url = "https://mzcommons.github.io/mzlab/docs/"
    assert url in (ROOT / "mzlab" / "web" / "help-about.js").read_text(encoding="utf-8")
    assert url not in (ROOT / "mzlab" / "web" / "index.html").read_text(encoding="utf-8"), "the link is in the (i) popup alone"
    assert "tools/build_manual.py --out site/docs" in (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")


def test_every_command_the_interface_shows_is_named_on_a_page():
    import manual_coverage
    assert manual_coverage.gaps(manual_coverage.pages_text()) == []


def test_a_new_command_without_a_page_fails_and_a_dormant_one_does_not():
    import manual_coverage as mc
    cmds = '"cmd.alpha.name": "Alpha tool", "cmd.beta.name": "Beta tool", "cmd.gamma.name": "Gamma tool…"'
    barra = '{ id: "beta", feature: "beta", run: f }'
    feats = 'return { beta: on("beta"), lists: true }'
    assert mc.gaps("the alpha tool is here", cmds, barra, feats) == [("gamma", "Gamma tool…")]   # beta is dormant, so it needs no page
    assert mc.gaps("alpha tool, gamma tool", cmds, barra, feats) == []
    assert mc.gaps("alpha tool, gamma tool", cmds, barra, feats.replace('"beta")', '"beta", true)')) == [("beta", "Beta tool")]   # on by default: it does


def test_a_generated_command_page_keeps_its_headings_and_a_clipped_body():
    body = "# `x`: command reference\n\n## `x run`\n\n" + "word " * 300 + "\n"
    e = manual_search.sections("cli/ref-x.md", body)
    run = [r for r in e if r[3] == "`x run`" or r[3] == "x run"]
    assert run and len(run[0][4]) <= manual_search.GENERATED_BODY + 1 and run[0][4].endswith("…")
    full = manual_search.sections("data/x.md", body)
    assert max(len(r[4]) for r in full) > 1000   # a written page is never clipped


def test_search_index_round_trip_unicode_cli_and_js(tmp_path):
    """Lossless LZ77 round-trip across Unicode, escapes, overlaps, legacy format, and the real docs/manual/search.js reader."""
    import json
    import shutil
    import subprocess

    entries = [
        ["cli/ref-x.html", "", "CLI — µg/L", "CLI — µg/L", "Use --json and --out with mzlab-cli flow run ± 0.5 Da; ~ literal ~~ double \"q\" \\s 🧪🧪🧪🧪🧪"],
        ["cli/ref-x.html", "run-flag", "CLI — µg/L", "Run flag", "RepeatedRepeatedRepeatedRepeated aaaaaaaaaaaa café 日本語 … ° →"],
        ["guide/y.html", "", "Guide", "Guide", "Use --json and --out with mzlab-cli flow run ± 0.5 Da; plain text."],
    ]
    data = manual_search.data_js(entries)
    assert data.startswith("window.MZ_DOCS=[")
    assert manual_search.read_js(data) == entries
    legacy = "window.MZ_DOCS=" + json.dumps([entries[0], ["", "run-flag", "", "Run flag", entries[1][4]], entries[2]], ensure_ascii=False) + ";\n"
    assert manual_search.read_js(legacy) == entries

    node = shutil.which("node")
    if node is None:
        return
    out = tmp_path / "docs"
    assert build_manual.build(out) == []
    script = out / "search-data.js"
    raw = script.read_text(encoding="utf-8")
    want = manual_search.read_js(raw)
    js_check = (
        "const fs=require('fs'),vm=require('vm');"
        "function el(tag){return{tagName:tag.toUpperCase(),children:[],attrs:{},hidden:false,value:'',textContent:'',className:'',id:'',"
        "setAttribute(k,v){this.attrs[k]=String(v);},getAttribute(k){return this.attrs[k]??null;},removeAttribute(k){delete this.attrs[k];},"
        "appendChild(c){this.children.push(c);return c;},insertBefore(c){this.children.push(c);return c;},scrollIntoView(){},"
        "addEventListener(t,f){(this._ev=this._ev||{})[t]=f;},querySelector(s){if(s==='.sp')return{};if(!this._q)this._q={};"
        "return this._q[s]||(this._q[s]=el(s==='#res'?'ul':s==='#stat'?'div':'input'));},"
        "set innerHTML(_){},focus(){},select(){}};}"
        "const form=el('form'),header=el('header'),input=form.querySelector('#q'),list=form.querySelector('#res');"
        "const doc={currentScript:el('script'),querySelector(s){return s==='header.top'?header:null;},"
        "createElement(t){return t==='form'?form:el(t);},addEventListener(){}};"
        "const ctx={window:{location:{href:''}},document:doc,JSON,Array,String,Math};ctx.window.document=doc;"
        "vm.runInNewContext(fs.readFileSync(process.argv[1],'utf8'),ctx);"
        "vm.runInNewContext(fs.readFileSync(process.argv[2],'utf8'),ctx);"
        "input.value=process.argv[3];input._ev.input();"
        "const hits=list.children.map(li=>({h:li.children[0]?.textContent||'',p:li.children[1]?.textContent||''}));"
        "console.log(JSON.stringify({len:hits.length,hits,url:ctx.window.location.href}));"
    )
    res = subprocess.run([node, "-e", js_check, str(script), str(ROOT / "docs/manual/search.js"), "--json"], check=True, capture_output=True, text=True)
    got = json.loads(res.stdout)
    assert got["len"] > 0 and any(h["h"] for h in got["hits"]), got

    # Also verify exact decoded entries match Python read_js byte-for-byte in the real JS decoder.
    edge_file = tmp_path / "edge.js"
    edge_file.write_text(data, encoding="utf-8")
    js_decode = (
        "const fs=require('fs'),vm=require('vm');"
        "let captured=null;"
        "const form=el('form'),header=el('header'),input=form.querySelector('#q'),list=form.querySelector('#res');"
        "function el(tag){return{tagName:tag.toUpperCase(),children:[],attrs:{},hidden:false,value:'',textContent:'',className:'',id:'',"
        "setAttribute(k,v){this.attrs[k]=String(v);},getAttribute(k){return this.attrs[k]??null;},removeAttribute(k){delete this.attrs[k];},"
        "appendChild(c){this.children.push(c);return c;},insertBefore(c){this.children.push(c);return c;},scrollIntoView(){},"
        "addEventListener(t,f){(this._ev=this._ev||{})[t]=f;},querySelector(s){if(s==='.sp')return{};if(!this._q)this._q={};"
        "return this._q[s]||(this._q[s]=el(s==='#res'?'ul':s==='#stat'?'div':'input'));},"
        "set innerHTML(_){},focus(){},select(){}};}"
        "const doc={currentScript:el('script'),querySelector(s){return s==='header.top'?header:null;},"
        "createElement(t){return t==='form'?form:el(t);},addEventListener(){}};"
        "const origParse=JSON.parse;const wrappedJSON={parse(s){const v=origParse(s);if(Array.isArray(v)&&Array.isArray(v[0]))captured=v;return v;}};"
        "const ctx={window:{location:{href:''}},document:doc,JSON:wrappedJSON,Array,String,Math};ctx.window.document=doc;"
        "vm.runInNewContext(fs.readFileSync(process.argv[1],'utf8'),ctx);"
        "vm.runInNewContext(fs.readFileSync(process.argv[2],'utf8'),ctx);"
        "for(let k=1;k<captured.length;k++)if(!captured[k][0]){captured[k][0]=captured[k-1][0];captured[k][2]=captured[k-1][2];}"
        "const out={rows:captured};"
        "if(process.argv[3]){input.value=process.argv[3];input._ev.input();out.hits=list.children.length;}"
        "console.log(JSON.stringify(out));"
    )
    dec_edge = json.loads(subprocess.run([node, "-e", js_decode, str(edge_file), str(ROOT / "docs/manual/search.js"), "mzlab-cli"], check=True, capture_output=True, text=True).stdout)
    assert dec_edge["rows"] == entries and dec_edge["hits"] >= 2, dec_edge
    dec_full = json.loads(subprocess.run([node, "-e", js_decode, str(script), str(ROOT / "docs/manual/search.js"), "flow run"], check=True, capture_output=True, text=True).stdout)
    assert dec_full["rows"] == want and dec_full["hits"] >= 1, dec_full["hits"]
