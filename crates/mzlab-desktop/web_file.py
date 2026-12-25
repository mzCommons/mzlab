"""The page of the app in one file, `web.pack`: beside the program on a Mac (Contents/Resources: the program there is two programs, one for each processor,
and would hold the page twice), compiled into it on Windows and Linux (build.rs). Read by src/web_file.rs, which has the layout too: `mzweb/2\\n`, the length
of the index (8 bytes, little endian), the index [[path, start, stored, size, form], ...], then the files. Forms: 0 as it is, 1 brotli, 2 and 3 an mzML whose
arrays were unpacked first (half the size: the numbers repeat, their zlib streams do not). Such a file is packed that way only when zlib gives back every byte
of it. Called by prepare.py; it needs `node` (brotli at quality 11), which every runner has."""
import array
import base64
import json
import re
import shutil
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

MAGIC = b"mzweb/2\n"
NAME = "web.pack"
# FILE... -> FILE.br beside each, four at a time (the threads of node); the window is as large as the file asks for, as the reader has to hold it
NODE = """const fs=require('fs'),z=require('zlib'),c=z.constants,dir=process.argv[1];
for(const f of fs.readdirSync(dir)){const b=fs.readFileSync(dir+'/'+f),w=Math.min(24,Math.max(16,Math.ceil(Math.log2(b.length+1))));
z.brotliCompress(b,{params:{[c.BROTLI_PARAM_QUALITY]:+process.argv[2],[c.BROTLI_PARAM_LGWIN]:w,[c.BROTLI_PARAM_SIZE_HINT]:b.length}},(e,o)=>{if(e)throw e;fs.writeFileSync(dir+'/'+f+'.br',o)})}"""


def brotli(bodies: list[bytes], quality: int = 11) -> list[bytes]:
    with tempfile.TemporaryDirectory() as d:
        for i, b in enumerate(bodies):
            (Path(d) / str(i)).write_bytes(b)
        subprocess.run(["node", "-e", NODE, d, str(quality)], check=True)
        return [(Path(d) / f"{i}.br").read_bytes() for i in range(len(bodies))]


def columns(b: bytes) -> bytes:
    """The numbers of 8 bytes as differences from the one before, first bytes first; bytes that are not whole numbers stay as they are."""
    if len(b) % 8:
        return b
    v = array.array("Q", b)
    if sys.byteorder == "big":
        v.byteswap()
    d = b"".join(((x - y) % (1 << 64)).to_bytes(8, "little") for x, y in zip(v, [0, *v], strict=False))
    return b"".join(d[k::8] for k in range(8))


def unpacked(mzml: bytes) -> tuple[bytes, bytes] | None:
    """The mzML with its arrays apart, as bytes (form 2) and in columns (form 3); None when no array can be told apart."""
    arrays = []

    def take(m: re.Match) -> bytes:
        try:
            raw = zlib.decompress(base64.b64decode(m[1], validate=True)) if m[1] else b""
        except (ValueError, zlib.error):
            return m[0]
        if m[1] and (not raw or base64.b64encode(zlib.compress(raw)) != m[1]):
            return m[0]
        arrays.append(raw)
        return b"<binary></binary>"

    text = re.sub(rb"<binary>([^<]*)</binary>", take, mzml)
    if not any(arrays):
        return None
    head = b"".join(n.to_bytes(4, "little") for n in (len(arrays), *map(len, arrays)))
    return head + b"".join(arrays) + text, head + b"".join(map(columns, arrays)) + text


def forms(files: list[bytes], names: list[str]) -> list[tuple[int, bytes]]:
    """The form of each file and the bytes that brotli gets."""
    out = [(1, f) for f in files]
    both = {i: u for i, f in enumerate(files) if names[i].endswith(".mzML") and (u := unpacked(f))}
    sizes = [len(z) for z in brotli([u for pair in both.values() for u in pair], 9)]
    for (i, pair), a, b in zip(both.items(), sizes[::2], sizes[1::2], strict=True):
        out[i] = (3, pair[1]) if b < a else (2, pair[0])
    return out


def build(dist: Path, out: Path) -> None:
    """Writes `out` with every file of `dist`."""
    if not shutil.which("node"):
        sys.exit("the page of the app needs the node program (https://nodejs.org)")
    files = sorted(p for p in dist.rglob("*") if p.is_file())
    names, raws = ["/" + f.relative_to(dist).as_posix() for f in files], [f.read_bytes() for f in files]
    ready = forms(raws, names)
    index, bodies, at = [], [], 0
    for name, raw, (form, _), z in zip(names, raws, ready, brotli([b for _, b in ready]), strict=True):
        form, body = (form, z) if len(z) < len(raw) else (0, raw)
        index.append([name, at, len(body), len(raw), form])
        bodies.append(body)
        at += len(body)
    head = json.dumps(index, separators=(",", ":")).encode()
    out.write_bytes(b"".join([MAGIC, len(head).to_bytes(8, "little"), head, *bodies]))
    print(f"{out.name}: {len(files)} files, {sum(map(len, raws))} -> {out.stat().st_size} B")
