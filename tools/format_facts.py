#!/usr/bin/env python3
"""Dev-only: prints FORMAT FACTS and COUNTS of real lab files, never a name, path, sample name or data value (stdlib only, no product logic).

The owner runs it on a folder or file on their own computer and pastes the plain text back:
    python3 tools/format_facts.py PATH [PATH ...]

Redaction is by construction: the report is built only from counters and from strings that pass a whitelist (stream and column names of a fixed
fixed vocabulary or shape, version numbers, integer counts). A file name, folder name, sample name, vial, operator or numeric data value is never read into the
report. As a last guard the text is refused (exit 3, nothing printed) if it contains a file or folder name of the input.
Exit codes: 0 report printed; 2 usage or nothing readable; 3 refused (the report could identify a file).
"""
from __future__ import annotations

import collections
import os
import re
import struct
import sys

OLE_MAGIC = bytes.fromhex("D0CF11E0A1B11AE1")
END, FREE = 0xFFFFFFFE, 0xFFFFFFFF
SAFE_NAME = re.compile(r"^[A-Za-z][A-Za-z_]{1,31}[0-9]*$")  # a storage or stream name written by the software, digits become '#'
# Fixed vocabularies: a parameter id or column name is printed only if it is listed here; anything else is counted as "<other>"
# (a method stream can hold free text such as a compound or sample name, and a header can hold anything).
TAG_SHAPE = re.compile(r"^[A-Z][A-Za-z0-9]{0,11}$")  # what a candidate looks like; NOT a whitelist
KNOWN_TAGS = frozenset("DP CE CES DPS EP CEP CXP FT Q1RES Q3RES IS TEM CUR GS1 GS2 CAD IHT DT".split())
KNOWN_COLUMNS = frozenset(["id", "name", "smiles", "inchi", "inchikey", "formula", "molecular formula", "major isotope mass",
    "monoisotopic mass", "exact mass", "mass", "molecular weight", "metabolite id", "precursor id", "precursor smiles", "precursor name",
    "reaction", "reaction type", "enzymes", "enzyme", "biosystem", "cyp", "cyp isoform", "score", "logp"])
TAG_STREAMS = ("MassRangeEx", "ParameterData")  # the only streams whose UTF-16 tags are listed (parameter ids, never free text)
MAX_LIST = 60  # lines per section


class Counts:
    """Named counters; every key is a whitelisted string chosen here or checked against a pattern."""

    def __init__(self):
        self.c = collections.Counter()

    def add(self, key, n=1):
        self.c[key] += n

    def lines(self, prefix=""):
        items = sorted(self.c.items(), key=lambda kv: (-kv[1], kv[0]))
        out = [f"{prefix}{k}  x{v}" for k, v in items[:MAX_LIST]]
        if len(items) > MAX_LIST:
            out.append(f"{prefix}(+{len(items) - MAX_LIST} more kinds)")
        return out


class Ole:
    """Minimal OLE2 reader: the stream paths and the bytes of one stream on demand; nothing is kept but the FAT, directory and mini stream."""

    def __init__(self, f, size):
        self.f, self.size = f, size
        h = self._at(0, 512)
        if h[:8] != OLE_MAGIC:
            raise ValueError("not ole")
        ss_shift, mss_shift = struct.unpack_from("<HH", h, 0x1E)
        if ss_shift not in (9, 12) or mss_shift != 6:
            raise ValueError("odd sector size")
        self.ss, self.mss = 1 << ss_shift, 1 << mss_shift
        n_fat, dir0, self.cutoff = struct.unpack_from("<III", h, 0x2C)[0], struct.unpack_from("<I", h, 0x30)[0], struct.unpack_from("<I", h, 0x38)[0]
        mfat0, dif0, n_dif = struct.unpack_from("<III", h, 0x3C)[0], struct.unpack_from("<I", h, 0x44)[0], struct.unpack_from("<I", h, 0x48)[0]
        difat = list(struct.unpack_from("<109I", h, 0x4C))
        seen, s = set(), dif0
        for _ in range(min(n_dif, size // self.ss + 1)):
            if s >= END or s in seen:
                break
            seen.add(s)
            v = struct.unpack(f"<{self.ss // 4}I", self._sector(s))
            difat += v[:-1]
            s = v[-1]
        self.fat = []
        for s in difat[:n_fat]:
            if s < END:
                self.fat += struct.unpack(f"<{self.ss // 4}I", self._sector(s))
        self._load_dir(dir0, mfat0)

    def _load_dir(self, dir0, mfat0):
        raw = self._chain(dir0)
        self.entries = []  # (name, type, left, right, child, start, size)
        for i in range(0, len(raw) - 127, 128):
            e = raw[i:i + 128]
            n = struct.unpack_from("<H", e, 64)[0]
            name = e[:max(0, n - 2)].decode("utf-16le", "replace") if 0 < n <= 64 else ""
            left, right, child = struct.unpack_from("<III", e, 68)
            start = struct.unpack_from("<I", e, 116)[0]
            sz = struct.unpack_from("<Q", e, 120)[0] & (0xFFFFFFFF if self.ss == 512 else 0xFFFFFFFFFFFFFFFF)
            self.entries.append((name, e[66], left, right, child, start, sz))
        self.minifat = list(struct.unpack(f"<{len(m) // 4}I", m)) if (m := self._chain(mfat0)) else []
        self.ministream = self._chain(self.entries[0][5], self.entries[0][6]) if self.entries else b""

    def _at(self, off, n):
        self.f.seek(off)
        return self.f.read(n)

    def _sector(self, s):
        return self._at((s + 1) * self.ss, self.ss)

    def _chain(self, start, size=None):
        out, seen = bytearray(), set()
        while start < END and start not in seen and len(out) <= self.size:
            seen.add(start)
            out += self._sector(start)
            start = self.fat[start] if start < len(self.fat) else END
        return bytes(out if size is None else out[:size])

    def read(self, i, cap=1 << 20):
        _, _, _, _, _, start, size = self.entries[i]
        size = min(size, cap)
        if size < self.cutoff:
            out, seen = bytearray(), set()
            while start < END and start not in seen and len(out) < size:
                seen.add(start)
                out += self.ministream[start * self.mss:(start + 1) * self.mss]
                start = self.minifat[start] if start < len(self.minifat) else END
            return bytes(out[:size])
        return self._chain(start, size)


def stream_paths(ole):
    """Every stream as (path, entry index); an iterative walk of the red-black tree, bounded by the entry count."""
    out, todo = [], [(ole.entries[0][4], "")] if ole.entries else []
    seen = set()
    while todo:
        i, base = todo.pop()
        if i >= len(ole.entries) or i in seen:
            continue
        seen.add(i)
        name, typ, left, right, child, _, _ = ole.entries[i]
        todo += [(left, base), (right, base)]
        p = f"{base}/{name}" if base else name
        if typ == 2:
            out.append((p, i))
        elif typ == 1:
            todo.append((child, p))
    return out


def shape(path):
    """The stream path with every number replaced by '#', or None-parts as '<other>' when a component is not of the safe shape."""
    parts = []
    for comp in path.split("/"):
        parts.append(re.sub(r"[0-9]+$", "#", comp) if SAFE_NAME.match(comp) else "<other>")
    return "/".join(parts)


def utf16_tags(b):
    """Whitelisted parameter ids stored as counted UTF-16 strings (u16 byte length, then the characters)."""
    out, i = [], 0
    while i + 4 <= len(b):
        n = struct.unpack_from("<H", b, i)[0]
        if 4 <= n <= 24 and n % 2 == 0 and i + 2 + n <= len(b):
            try:
                t = b[i + 2:i + 2 + n].decode("utf-16le")
            except UnicodeDecodeError:
                t = ""
            if TAG_SHAPE.match(t):
                out.append(t)
                i += 2 + n
                continue
        i += 1
    return out


class Wiff:
    """Counters of the Sciex .wiff files."""

    def __init__(self):
        self.wiff = Counts()  # file-level counts
        self.wiff_samples_per_file = Counts()
        self.wiff_exp_per_sample = Counts()
        self.wiff_streams = Counts()  # shape of a stream under an experiment, counted per file
        self.wiff_sizes = collections.defaultdict(set)
        self.wiff_codes = Counts()
        self.wiff_tags = Counts()  # (scan code, parameter id) per experiment

    def file(self, path):
        try:
            size = os.path.getsize(path)
            with open(path, "rb") as f:
                ole = Ole(f, size)
                paths = stream_paths(ole)
                self._wiff_walk(ole, paths)
        except (OSError, ValueError, struct.error, IndexError, MemoryError):
            self.wiff.add("could not be read as an OLE2 container")
            return
        self.wiff.add("read")
        self.wiff.add(".wiff.scan companion present" if os.path.exists(str(path) + ".scan") else ".wiff.scan companion absent")

    def _wiff_walk(self, ole, paths):
        samples, exps, shapes = set(), collections.defaultdict(set), {}
        for p, i in paths:
            m = re.match(r"SampleSubtree/Sample(\d+)/", p)
            if m:
                samples.add(m.group(1))
            e = re.match(r"MethodSubtree/Method(\d+)/.*?Experiment(\d+)/", p)
            if e:
                exps[e.group(1)].add((p.split("Experiment")[0], e.group(2)))
            if "/Experiment" in p and re.search(r"Experiment\d+/", p):
                shapes.setdefault(shape(p), []).append(i)
        self.wiff_samples_per_file.add(f"{len(samples)} samples")
        self.wiff.add("methods (MethodN): " + str(len(exps)))
        for m, es in exps.items():
            self.wiff_exp_per_sample.add(f"{len(es)} experiments in a method")
        for sh, idx in shapes.items():
            self.wiff_streams.add(sh, len(idx))
            for i in idx:
                self.wiff_sizes[sh].add(ole.entries[i][6])
        # per experiment: scan type code (u32 at +122 of ExperimentHeader) and the parameter ids of its MassRangeEx
        by_exp = collections.defaultdict(dict)
        for p, i in paths:
            e = re.match(r"(MethodSubtree/Method\d+/.*?Experiment\d+)/(.*)$", p)
            if e:
                by_exp[e.group(1)][e.group(2)] = i
        for ex, st in by_exp.items():
            code = "none"
            h = next((i for k, i in st.items() if k == "ExperimentHeader"), None)
            if h is not None:
                b = ole.read(h, 4096)
                code = str(struct.unpack_from("<I", b, 122)[0]) if len(b) >= 126 else "short"
            self.wiff_codes.add(f"scan type code {code}")
            tags = set()
            for k, i in st.items():
                if k.split("/")[-1].startswith(TAG_STREAMS) or "MassRange" in k:
                    tags.update(utf16_tags(ole.read(i)))
            for t in sorted(tags & KNOWN_TAGS):
                self.wiff_tags.add(f"scan type code {code}: parameter id {t}")
            if tags - KNOWN_TAGS:
                self.wiff_tags.add(f"scan type code {code}: parameter ids not in the vocabulary: {len(tags - KNOWN_TAGS)} per experiment (<other>)")


def thermo_version(r, path):
    try:
        with open(path, "rb") as f:
            h = f.read(40)
    except OSError:
        r.raw_versions.add("unreadable")
        return
    if len(h) < 40 or struct.unpack_from("<H", h, 0)[0] != 0xA101 or h[2:20].decode("utf-16le", "replace") != "Finnigan\0":
        r.raw_versions.add("not a Thermo header")
        return
    r.raw_versions.add(f"version {struct.unpack_from('<I', h, 36)[0]}")


def delimited_header(r, path):
    try:
        with open(path, "rb") as f:
            head = f.read(65536)
    except OSError:
        return
    bom = head.startswith(b"\xef\xbb\xbf")
    text = head[3:].decode("utf-8", "replace") if bom else head.decode("utf-8", "replace")
    line = text.split("\n", 1)[0].rstrip("\r")
    low = line.lower()
    if "smiles" not in low or not any(w in low for w in ("formula", "mass", "reaction", "metabolite", "precursor")):
        return
    delim = max(",\t;|", key=line.count)
    cols = [c.strip().strip('"') for c in line.split(delim)]
    shown = [" ".join(c.lower().split()) if " ".join(c.lower().split()) in KNOWN_COLUMNS else "<other>" for c in cols]
    name = {",": "comma", "\t": "tab", ";": "semicolon", "|": "pipe"}[delim]
    r.csv_headers.add(f"[{name}] " + " | ".join(shown))
    crlf = "CRLF" if "\r\n" in text else "LF"
    quoted = "quoted header" if '"' in line else "unquoted header"
    r.csv_shape.add(f"{len(cols)} columns, delimiter {name}, {quoted}, {'BOM' if bom else 'no BOM'}, {crlf}")


class Report:
    def __init__(self):
        self.kinds = Counts()
        self.raw_versions = Counts()
        self.w = Wiff()
        self.wiff2 = Counts()
        self.csv_headers = Counts()
        self.csv_shape = Counts()
        self.names = set()  # file and folder names met, for the final guard only; never printed

    # ---- Sciex .wiff
    def sciex(self, path):
        self.w.file(path)

    def sciex2(self, path):
        try:
            with open(path, "rb") as f:
                h = f.read(16)
            kind = "OLE2" if h[:8] == OLE_MAGIC else "SQLite" if h[:15] == b"SQLite format 3" else "other"
        except OSError:
            kind = "unreadable"
        self.wiff2.add(f"container: {kind}")

    def walk(self, root):
        files = []
        self.names.add(os.path.basename(os.path.abspath(root)))
        if os.path.isfile(root):
            files = [root]
        else:
            for d, dirs, fs in os.walk(root):
                self.names.update(dirs)
                for dn in list(dirs):
                    if dn.lower().endswith(".raw"):  # a vendor directory .raw (not Thermo): counted, not opened
                        self.kinds.add(".raw directory (not a Thermo file)")
                        dirs.remove(dn)
                files += [os.path.join(d, x) for x in fs]
        for p in files:
            base = os.path.basename(p)
            self.names.add(base)
            low = base.lower()
            if low.endswith(".raw"):
                self.kinds.add(".raw")
                thermo_version(self, p)
            elif low.endswith(".wiff2"):
                self.kinds.add(".wiff2")
                self.sciex2(p)
            elif low.endswith(".wiff"):
                self.kinds.add(".wiff")
                self.sciex(p)
            elif low.endswith((".csv", ".tsv", ".txt")):
                self.kinds.add("delimited text")
                delimited_header(self, p)
            else:
                self.kinds.add("other")

    def text(self):
        out = ["mzLab format facts (counts and formats only; no names, paths or values)", ""]
        out += ["Files seen"] + self.kinds.lines("  ")
        if self.raw_versions.c:
            out += ["", "Thermo .raw: file version"] + self.raw_versions.lines("  ")
        if self.w.wiff.c:
            out += ["", "Sciex .wiff: files"] + self.w.wiff.lines("  ")
            out += ["Sciex .wiff: samples per file"] + self.w.wiff_samples_per_file.lines("  ")
            out += ["Sciex .wiff: experiments per method"] + self.w.wiff_exp_per_sample.lines("  ")
            out += ["Sciex .wiff: experiment scan type codes (u32 at +122 of ExperimentHeader)"] + self.w.wiff_codes.lines("  ")
            out += ["Sciex .wiff: method streams under an experiment (stream shape, count, distinct byte sizes)"]
            for k, v in sorted(self.w.wiff_streams.c.items(), key=lambda kv: (-kv[1], kv[0]))[:MAX_LIST]:
                sizes = sorted(self.w.wiff_sizes[k])
                out.append(f"  {k}  x{v}  sizes {sizes[:6]}{'+' if len(sizes) > 6 else ''}")
            out += ["Sciex .wiff: parameter ids in MassRangeEx / ParameterData streams, per scan type code (experiments that hold it)"]
            out += self.w.wiff_tags.lines("  ")
        if self.wiff2.c:
            out += ["", "Sciex .wiff2"] + self.wiff2.lines("  ")
        if self.csv_headers.c:
            out += ["", "BioTransformer-like CSV: header line (column names), files with it"] + self.csv_headers.lines("  ")
            out += ["BioTransformer-like CSV: layout"] + self.csv_shape.lines("  ")
        return "\n".join(out) + "\n"


def leaks(text, names):
    """True if the report contains a file or folder name of the input (compared in lower case, names of 4 or more characters, full name or stem)."""
    low = text.lower()
    for n in names:
        for cand in {n.lower(), os.path.splitext(n)[0].lower()}:
            if len(cand) >= 4 and cand in low and cand not in ("raw", "wiff", "wiff2", "scan"):
                return True
    return False


def main(argv):
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__, file=sys.stderr)
        return 2
    r = Report()
    for a in argv:
        if not os.path.exists(a):
            print("error: an input path does not exist", file=sys.stderr)
            return 2
        r.walk(a)
    if not r.kinds.c:
        print("error: no files found", file=sys.stderr)
        return 2
    text = r.text()
    if leaks(text, r.names):
        print("refused: the report would contain a file or folder name of the input; nothing printed", file=sys.stderr)
        return 3
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
