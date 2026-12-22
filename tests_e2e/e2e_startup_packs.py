"""Start-up packs on the built site (tools/startup_packs.py, carica.js; docs/agenti/startup.md). With the packs: every classic script of
the loader's list that the build packed runs as an inline script, in the order of the list and one task each, the page's CSP refuses
none, no packed script is asked for as a file, the load event of the page comes after every start-up script, and a script asked by name
meanwhile goes in after the list. Without them (a pack missing as for a page of another build, not reachable, not JSON) the files are
read one by one and the page ends the same: same globals, no error. A smartphone and the desktop app ask for no pack.
Needs the built site with the engine (python3 tools/prepara_sito.py)."""
# covers: mzlab/web/carica.js, tools/startup_packs.py, tools/build_site.py
from pathlib import Path
import json, re, socket, subprocess, sys
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port, hold
from lib_startup import PACK, scripts_as_files

sys.path.insert(0, str(ROOT / "tools"))
import startup_packs  # noqa: E402

SITE = ROOT / "site"
INIT = r"""(() => { if (window.top !== window) return;      // not in the frames of the page
  const m = window.__p = { csp: [], err: [], batch: 0, atLoad: null, lazy: null };
  document.addEventListener("securitypolicyviolation", e => m.csp.push(e.violatedDirective + " " + (e.blockedURI || "")));
  window.addEventListener("error", e => m.err.push(String(e.message)));
  window.addEventListener("unhandledrejection", e => m.err.push("rejection: " + String(e.reason)));
  // the callback of a MutationObserver is a microtask: packed scripts added in one task would arrive together
  new MutationObserver(rs => { let n = 0; rs.forEach(r => r.addedNodes.forEach(x => { if (x.tagName === "SCRIPT" && !x.src && x.text.includes("//# sourceURL=static/")) n++; })); m.batch = Math.max(m.batch, n); })
    .observe(document, { childList: true, subtree: true });
  // at the load event every start-up script has run: the promises of loadScript(n) are settled, so one task later the answer is in
  window.addEventListener("load", () => {
    let state = "pending";
    Promise.all((window.__names || []).map(n => loadScript(n))).then(() => { state = "done"; }, e => { state = "failed: " + e; });
    const ch = new MessageChannel(); ch.port1.onmessage = () => { m.atLoad = state; m.frameAtLoad = document.head.querySelectorAll("iframe").length; }; ch.port2.postMessage(0);
  });
  if (window.__lazy) { const iv = setInterval(() => { if (!window.loadScript) return; clearInterval(iv); loadScript(window.__lazy).then(() => { m.lazy = "ok"; }, e => { m.lazy = String(e); }); }, 0); }
  try { localStorage.setItem("mzlab.tour.lr", JSON.stringify({ state: "skipped" })); localStorage.setItem("mzlab.bar.hint", "1"); } catch (_) {} })()"""
# SharedArrayBuffer: a context without the service worker (the visits with a route) is not cross-origin isolated
SNAP = r"""(() => { const sc = [...document.scripts], own = ["__p", "__names", "__lazy", "__TAURI__", "SharedArrayBuffer"], name = s => (/\n\/\/# sourceURL=static\/(\S+)\n$/.exec(s.text) || [])[1];
  return { inline: sc.filter(s => !s.src).map(name).filter(Boolean), order: sc.map(s => s.src ? s.getAttribute("src").replace(/^static\//, "") : name(s)).filter(Boolean),
  src: sc.filter(s => s.src).map(s => s.getAttribute("src")), frames: document.head.querySelectorAll("iframe").length, p: __p,
  globals: Object.getOwnPropertyNames(window).filter(k => !own.includes(k) && !/^\d+$/.test(k)).sort() }; })()"""

errs = []
def check(name, ok, detail=""):
    print("  ", "ok  " if ok else "FAIL", name, detail if not ok else "")
    if not ok: errs.append(name)

def ready(pg):
    pg.wait_for_function("() => window.qqReady === true && document.readyState === 'complete' && window.__p && __p.atLoad !== null", timeout=90000)

PAGE = "(new page)"      # in the list of the files asked for: the isolation reload of a first visit starts a second page, before or after the snapshot
def pages_of(asked):
    """The files asked for by each page of a visit."""
    cut = [i for i, a in enumerate(asked) if a == PAGE] + [len(asked)]
    return [asked[i + 1:j] for i, j in zip(cut, cut[1:])]

def visit(b, url, names, lazy=None, route=None, tauri=False, wait=True, also=None):
    """One first visit in a new context: (snapshot, script files the page asked for, packs it asked for, console lines).
    With a route the context has no service worker, which would answer past the route."""
    ctx = b.new_context(viewport={"width": 1400, "height": 900}, **({"service_workers": "block"} if route or also else {}))
    ctx.add_init_script("window.__names = %s; window.__lazy = %s; %s" % (json.dumps(names), json.dumps(lazy), "window.__TAURI__ = {};" if tauri else ""))
    ctx.add_init_script(INIT)
    if route == "empty": scripts_as_files(ctx)
    elif route: ctx.route(PACK, route)
    if also: ctx.route(*also)
    pg = ctx.new_page()
    asked, packs, lines = [], [], []
    pg.on("request", lambda r: (packs if PACK.search(r.url) else asked).append(r.url.split("/static/", 1)[-1]) if "/static/" in r.url and (r.resource_type == "script" or PACK.search(r.url)) else None)
    pg.on("framenavigated", lambda f: asked.append(PAGE) if f == pg.main_frame else None)
    pg.on("console", lambda m: lines.append(m.type + ": " + m.text[:300]))
    pg.on("pageerror", lambda e: lines.append("pageerror: " + str(e)[:300]))
    pg.goto(url)
    if wait:
        ready(pg)
        hold(pg, 1500)          # the isolation reload of a first visit (browser.js) comes and goes
        ready(pg)
        pg.evaluate("() => window.QTOOLS && QTOOLS.ensure ? QTOOLS.ensure().then(() => 1) : 0")      # the tool package comes at an idle moment, with globals of its own: every visit is read with it in
    else:
        pg.wait_for_function("() => !!window.loadScript && document.readyState !== 'loading'", timeout=30000)
        hold(pg, 1500)
    snap = pg.evaluate(SNAP)
    ctx.close()
    return snap, asked, packs, lines

def clean(name, snap, lines):
    check(f"{name}: no script refused by the CSP", not snap["p"]["csp"] and not [x for x in lines if "Content Security Policy" in x], str(snap["p"]["csp"] or lines[:3]))
    check(f"{name}: no error in the page", not snap["p"]["err"] and not [x for x in lines if x.startswith("pageerror")], str(snap["p"]["err"] or lines[:3]))
    check(f"{name}: load event after every start-up script", snap["p"]["atLoad"] == "done", str(snap["p"]["atLoad"]))
    check(f"{name}: nothing left in <head> holding the load event", snap["frames"] == 0 and snap["p"].get("frameAtLoad") == 0)

if not (SITE / "sw.js").exists():
    print("SKIP: no site/ (python3 tools/build_site.py)"); sys.exit(0)
MEMBERS = startup_packs.members(SITE / "static")
IDS = re.search(r'<meta name="%s" content="([^"]*)">' % startup_packs.META, (SITE / "index.html").read_text(encoding="utf-8"))
if not MEMBERS or not IDS:
    print("FAILED: the built site has no start-up packs"); sys.exit(1)
IDS = IDS.group(1).split()
LIST = startup_packs.loader_list((ROOT / "mzlab" / "web" / "carica.js").read_text(encoding="utf-8")) + ["upload-helpers.js", "shell.js"]
NAMES = [n[2:] if n.startswith("m:") else n for n in LIST]

PORT = free_port()
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(SITE)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: socket.create_connection(("127.0.0.1", PORT), 0.2).close(); break
    except OSError: pass
URL = f"http://127.0.0.1:{PORT}/"
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        print("with the packs:")
        packed, asked, packs, lines = visit(b, URL + "#/data", LIST)
        check("every packed script ran inline, in the order of the list", packed["inline"] == MEMBERS, f"{len(packed['inline'])} of {len(MEMBERS)}")
        check("one packed script per task", packed["p"]["batch"] == 1, str(packed["p"]["batch"]))
        check("no packed script asked for as a file", not [a for a in asked if a in MEMBERS], str([a for a in asked if a in MEMBERS][:5]))
        check("every pack asked for", sorted(set(packs)) == sorted(f"{startup_packs.PREFIX}{i}.json" for i in IDS), str(packs))
        clean("packs", packed, lines)
        tags = packed["src"]
        left = [n for n in NAMES if n not in MEMBERS and "static/" + n not in tags]
        check("the rest of the list still runs as files", not left, str(left[:5]))
        # the order of the loader: the classic scripts of the list, upload-helpers.js and shell.js, then the modules
        todo = startup_packs.classic(SITE / "static") + ["upload-helpers.js", "shell.js"] + [n[2:] for n in LIST if n.startswith("m:")]
        ran = [n for n in packed["order"] if n in todo]
        check("packed scripts and files together in the order of the list", ran == todo, str([(a, b) for a, b in zip(ran, todo) if a != b][:3]))
        ahead = [n for n in startup_packs.classic(SITE / "static") if n not in MEMBERS]
        check("the files between the packed scripts are asked for once each", ahead and all(any(n in pg for pg in pages_of(asked)) and all(pg.count(n) <= 1 for pg in pages_of(asked)) for n in ahead),
              str([{n: pg.count(n) for n in ahead if pg.count(n) != 1} for pg in pages_of(asked)]))
        # xlsx.js is read on first use (carica.js): asked for here while the packs are still on their way
        early, _, _, lines = visit(b, URL + "#/data", LIST, lazy="xlsx.js")
        tags = early["src"]
        rest = [tags.index("static/" + n) for n in NAMES if "static/" + n in tags]
        check("a script asked by name during start-up goes in after the list", early["p"]["lazy"] == "ok" and "static/xlsx.js" in tags and tags.index("static/xlsx.js") > max(rest), str(early["p"]["lazy"]))
        clean("asked by name", early, lines)

        # the second part of the catalog fails once (carica.js tries it again): the packed scripts wait for the second try
        tries = []
        again, _, _, lines = visit(b, URL + "#/data", LIST, also=(re.compile(r"/static/lang/en-resto\.js$"), lambda r: (tries.append(1), r.abort() if len(tries) == 1 else r.continue_())))
        check("the rest of the catalog read at the second try, then every packed script inline", len(tries) == 2 and again["inline"] == MEMBERS, f"{len(tries)} tries, {len(again['inline'])} inline")
        clean("catalog at the second try", again, lines)

        print("without a pack (page of another build: 404):")
        for name, route in (("404", lambda r: r.fulfill(status=404, body="") if IDS[-1] in r.request.url else r.continue_()),
                            ("unreachable", lambda r: r.abort()),
                            ("not JSON", lambda r: r.fulfill(status=200, content_type="text/html", body="<!doctype html><title>x</title>") if IDS[0] in r.request.url else r.continue_()),
                            ("not a pack", lambda r: r.fulfill(status=200, content_type="application/json", body='{"a": 1}') if IDS[1 % len(IDS)] in r.request.url else r.continue_()),
                            ("empty packs (lib_startup.scripts_as_files)", "empty")):
            files, asked, packs, lines = visit(b, URL + "#/data", LIST, route=route)
            check(f"{name}: no script ran inline", files["inline"] == [], str(files["inline"][:3]))
            check(f"{name}: every packed script read as a file", not [m for m in MEMBERS if m not in asked], str([m for m in MEMBERS if m not in asked][:5]))
            if route != "empty": check(f"{name}: the page says why", any("start-up packs not used" in x for x in lines))
            clean(name, files, lines)
            check(f"{name}: same globals as with the packs", files["globals"] == packed["globals"], str(sorted(set(files["globals"]) ^ set(packed["globals"]))[:8]))

        print("where the packs are not for:")
        phone, asked, packs, _ = visit(b, URL + "?telefono=1", [], wait=False)
        check("smartphone: no pack asked for, nothing inline", not packs and phone["inline"] == [], str(packs))
        app, asked, packs, _ = visit(b, URL + "#/data", [], tauri=True, wait=False)
        check("desktop app (its own CSP): no pack asked for, nothing inline", not packs and app["inline"] == [], str(packs))
        b.close()
finally:
    srv.terminate()
print("FAILED:", errs) if errs else print("ALL OK")
sys.exit(1 if errs else 0)
