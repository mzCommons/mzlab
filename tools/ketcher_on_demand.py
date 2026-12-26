"""Loads two rare parts of the vendored Ketcher bundle only when they are used (DRAW-RARE-PARTS).

    python3 tools/ketcher_on_demand.py [--dry-run]

Ketcher mounts its macromolecules editor, hidden, at every start: a second editor with its own store and canvas (0.4 MB of script) that Disegno
never shows. Only the window that makes a monomer needs it. The changes to assets/index-*.js, all idempotent:
  - the macromolecules editor is mounted when something asks for it: `window.mzlabMonomers = 1` before the start, or the window event
    "mzlab-monomers" (draw.js, when the tool group «biology» is on),
  - the window that makes a monomer asks for it and waits; if the file cannot be had, it closes, gives the drawing back and says why,
  - the 3D viewer (Miew, 1.2 MB) already loads when it is opened: if its file cannot be had, its window says so (an import that fails took the
    whole editor down). `window.mzlabViewer` is the address of that file, for draw.js to take it ahead when its button is shown.
The site does not fetch the two files ahead (`ON_USE` of tools/site_packs.py).
Run after tools/ketcher_fast_edit.py, then tools/ketcher_npm.py for the digest. `tests/test_ketcher_on_demand.py` checks the bundle.
"""
import argparse
import re
import sys

from ketcher_fast_edit import bundle

W = r"[\w$]+"
NOTE = "This part of the editor could not be loaded. Check the internet connection, then open the page again."
# `Y=Q.disableMacromoleculesEditor?void 0:s.jsx(wYF,{toggle:y,isPolymerEditor:R});G.useEffect(` of the component that holds both editors
STATE = re.compile(rf"(,)({W}=({W})\.disableMacromoleculesEditor\?void 0:{W}\.jsx\({W},\{{toggle:{W},isPolymerEditor:{W}\}}\);)(({W})\.useEffect\()")
STATE_PUT = (r"\1mzM=\5.useState(!\3.disableMacromoleculesEditor||!!window.mzlabMonomers),\2"
             r'\5.useEffect(function(){var f=function(){mzM[1](!0)};window.addEventListener("mzlab-monomers",f);window.mzlabMonomers&&f();'
             r'window.mzlabViewer=new URL("VIEWER",import.meta.url).href;return function(){window.removeEventListener("mzlab-monomers",f)}},[]);\4')
# `children:c&&s.jsx(jYF,{togglerComponent:`
MOUNT = re.compile(rf"children:({W}&&{W}\.jsx\({W},\{{togglerComponent:)")
# `jYF=G.lazy(function(){return SCU(()=>import("./index.modern-55d8e3ef-Bmbn2Ea8.js"),[],import.meta.url)})`: the editor, without `.then`
MACRO = re.compile(rf'(({W})\.lazy\(function\(\)\{{return {W}\(\(\)=>import\("\./index\.modern-[\w-]+\.js"\),\[\],import\.meta\.url\))(\}}\))')
MACRO_PUT = r"\1.catch(function(){window.mzlabMonomers=-1;return{default:function(){return null}}})\3"
# `FbF=G.lazy(function(){return SCU(()=>import("./index.modern-DXchBnh0.js"),[],import.meta.url).then(function(F){return{default:F.default}})})`: Miew
MIEW = re.compile(rf'(({W})\.lazy\(function\(\)\{{return {W}\(\(\)=>import\("(?P<file>\./index\.modern-[\w-]+\.js)"\),\[\],import\.meta\.url\)\.then\(function\(({W})\)\{{return\{{default:\4\.default\}}\}}\))(\}}\))')
MIEW_PUT = rf'\1.catch(function(){{return{{default:function(){{return \2.createElement("p",{{role:"alert",style:{{padding:"16px"}}}},"{NOTE}")}}}}}})\5'
# `k5F=function(){var Q=vd(DY);return Q?s.jsx(E5F,{monomerCreationState:Q}):null}`
WIZARD = re.compile(rf"(function\(\)\{{var ({W})={W}\({W}\));return \2\?({W}\.jsx\({W},\{{monomerCreationState:\2\}}\)):null\}}")
# `function FQ(){return E6}function BjU(F){E6=F}function RjU(){E6=void 0}`: the macromolecules editor, once it exists
CORE = re.compile(rf"function ({W})\(\)\{{return ({W})\}}function {W}\(({W})\)\{{\2=\3\}}function {W}\(\)\{{\2=void 0\}}")


def patched(s: str) -> str:
    """The bundle text with the changes; ValueError when a place is not found exactly once."""
    if "mzlabMonomers" in s:
        return s
    core = CORE.findall(s)
    if len(core) != 1:
        raise ValueError(f"macromolecules editor: found {len(core)} times, expected 1")
    react = STATE.search(s)
    viewer = MIEW.search(s)
    if not react or not viewer:
        raise ValueError("editors component or 3D viewer: not found")
    fq, react = core[0][0], react.group(5)
    wizard = (rf'\1,m={react}.useState(0);{react}.useEffect(function(){{if(!\2||{fq}())return;window.mzlabMonomers=window.mzlabMonomers||1;'
              rf'window.dispatchEvent(new Event("mzlab-monomers"));var t=setInterval(function(){{if({fq}()){{clearInterval(t);m[1](1)}}'
              rf'else if(window.mzlabMonomers<0){{clearInterval(t);var e=window.ketcher.editor;e.closeMonomerCreationWizard(!0);e.errorHandler("{NOTE}")}}}},50);'
              rf"return function(){{clearInterval(t)}}}},[\2]);return \2&&{fq}()?\3:null}}")
    for name, find, put in (("state", STATE, STATE_PUT.replace("VIEWER", viewer["file"])), ("mount", MOUNT, r"children:mzM[0]&&\1"), ("macromolecules import", MACRO, MACRO_PUT),
                            ("3D viewer import", MIEW, MIEW_PUT), ("monomer window", WIZARD, wizard)):
        s, n = find.subn(put, s)
        if n != 1:
            raise ValueError(f"{name}: found {n} times, expected 1")
    return s


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    path = bundle()
    before = path.read_bytes().decode("utf8")
    try:
        after = patched(before)
    except ValueError as e:
        print(e)
        return 1
    print(f"page bundle {len(before)} -> {len(after)} characters")
    if not a.dry_run:
        path.write_bytes(after.encode("utf8"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
