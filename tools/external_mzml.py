"""The mzML reader of the vendor-reference harness (`external_reference.py`): spectra and chromatograms as plain dicts, read
with the standard library alone so that it shares no code with the readers it checks."""
import base64
import math
import os
import re
import struct
import tempfile
import xml.etree.ElementTree as ET
import zlib
from pathlib import Path

MS_LEVEL, MS_POS, MS_NEG = "MS:1000511", "MS:1000130", "MS:1000129"
MS_CENTROID, MS_PROFILE = "MS:1000127", "MS:1000128"
MS_RT, MS_ISO_TARGET, MS_ISO_LOW, MS_ISO_HIGH = "MS:1000016", "MS:1000827", "MS:1000828", "MS:1000829"
MS_SEL_MZ, MS_CHARGE, MS_CE = "MS:1000744", "MS:1000041", "MS:1000045"
# Energy terms are compared as a value, not as the dissociation method (MS:1000045 for Thermo's NCE, as msconvert writes it, or MS:1000138).
ENERGY = {MS_CE, "MS:1000138", "MS:1000509", "MS:1002013", "MS:1002680"}
MS_MZ_ARR, MS_INT_ARR, MS_TIME_ARR = "MS:1000514", "MS:1000515", "MS:1000595"
MS_F32, MS_F64, MS_ZLIB = "MS:1000521", "MS:1000523", "MS:1000574"
NUMPRESS = {"MS:1002312", "MS:1002313", "MS:1002314", "MS:1002746", "MS:1002747", "MS:1002748"}
MS_TIC_CHROM, MS_SRM_CHROM, MS_SIM_CHROM = "MS:1000235", "MS:1001473", "MS:1001472"
UO_MIN, UO_SEC, UO_MS = "UO:0000031", "UO:0000010", "UO:0000028"


def _local(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def _params(el, groups: dict) -> dict:
    """cvParams of `el` (own and from referenceableParamGroupRef), accession -> (value, unitAccession)."""
    out = {}
    for ch in el:
        t = _local(ch.tag)
        if t == "referenceableParamGroupRef":
            out.update(groups.get(ch.get("ref"), {}))
        elif t == "cvParam":
            out[ch.get("accession")] = (ch.get("value") or "", ch.get("unitAccession") or "")
    return out


class EncodingError(ValueError):
    """A default array cannot be interpreted by this reference reader."""


def _time_divisor(unit: str) -> float:
    # Older fragments without a unit already use minutes.
    factors = {"": 1.0, UO_MIN: 1.0, UO_SEC: 60.0, UO_MS: 60000.0}
    if unit not in factors:
        raise EncodingError(f"unsupported time unit {unit}")
    return factors[unit]


def _array(bda, p: dict):
    """Decode one default array only when its numeric type and codec are unambiguous."""
    kinds = {MS_MZ_ARR, MS_INT_ARR, MS_TIME_ARR} & p.keys()
    if len(kinds) != 1:
        raise EncodingError("ambiguous array kind")
    kind = kinds.pop()
    if len({MS_F32, MS_F64} & p.keys()) != 1 or {"MS:1000519", "MS:1000520", "MS:1000522"} & p.keys():
        raise EncodingError(f"{kind}: expected float32 or float64")
    if NUMPRESS & p.keys() or len({MS_ZLIB, "MS:1000576"} & p.keys()) != 1:
        raise EncodingError(f"{kind}: expected zlib or no compression")
    blocks = [ch.text or "" for ch in bda if _local(ch.tag) == "binary"]
    if len(blocks) != 1:
        raise EncodingError(f"{kind}: expected one binary payload")
    raw = re.sub(r"[ \t\r\n]", "", blocks[0])
    length = bda.get("encodedLength")
    if length is not None and (not re.fullmatch(r"[+]?[0-9]+", length.strip()) or int(length) != len(raw)):
        raise EncodingError(f"{kind}: {len(raw)} base64 characters, encodedLength {length}")
    try:
        data = base64.b64decode(raw, validate=True)
        if MS_ZLIB in p and data:
            stream = zlib.decompressobj()
            data = stream.decompress(data)
            if not stream.eof or stream.unused_data:
                raise ValueError("incomplete zlib stream or trailing data")
    except (ValueError, zlib.error) as exc:
        raise EncodingError(f"{kind}: {exc}") from exc
    w, f = (4, "f") if MS_F32 in p else (8, "d")
    if len(data) % w:
        raise ValueError(f"{kind}: {len(data)} bytes for {w}-byte values")
    vals = list(struct.unpack(f"<{len(data) // w}{f}", data))
    if kind == MS_TIME_ARR:
        div = _time_divisor(p[MS_TIME_ARR][1])
        vals = [v / div for v in vals]
    return kind, vals


def _default_arrays(el, groups: dict, axis: str, name: str) -> dict:
    """Check each default array before centroid substitution or zero removal. Auxiliary arrays may have other lengths."""
    declared = el.get("defaultArrayLength")
    out = {name: None, "intensity": None, "default_length": None}
    try:
        if declared is not None:
            if not re.fullmatch(r"[+]?[0-9]+", declared.strip()):
                raise ValueError(f"invalid defaultArrayLength {declared}")
            out["default_length"] = int(declared)
        for ch in el.iter():
            if _local(ch.tag) != "binaryDataArray":
                continue
            params = _params(ch, groups)
            if axis not in params and MS_INT_ARR not in params:
                continue
            kind, vals = _array(ch, params)
            key = name if kind == axis else "intensity"
            if out[key] is not None:
                raise EncodingError(f"duplicate {key} array")
            if declared is not None and len(vals) != out["default_length"]:
                raise ValueError(f"{key}: {len(vals)} values, defaultArrayLength {declared}")
            out[key] = vals
    except ValueError as exc:
        out[name] = out["intensity"] = None
        out["array_error"] = str(exc)
        out["array_check"] = "encoding" if isinstance(exc, EncodingError) else "length"
    return out


def _minutes(val: str, unit: str) -> float:
    v = float(val)
    if not math.isfinite(v):
        raise ValueError("non-finite scan start time")
    return v / _time_divisor(unit)


def _polarity(p: dict) -> str | None:
    return "+" if MS_POS in p else "-" if MS_NEG in p else None


def _precursor(pre, groups: dict) -> dict:
    # `parent`: the scan the ion was isolated from (`spectrumRef`; a link to another file has no such attribute)
    out = {"parent": pre.get("spectrumRef") or None, "target": None, "low": None, "high": None, "selected": [], "charges": [], "charge": None, "activation": [], "ce": None}
    for ch in pre.iter():
        t = _local(ch.tag)
        if t == "isolationWindow":
            p = _params(ch, groups)
            for k, acc in (("target", MS_ISO_TARGET), ("low", MS_ISO_LOW), ("high", MS_ISO_HIGH)):
                if acc in p and p[acc][0]:
                    out[k] = float(p[acc][0])
        elif t == "selectedIon":
            p = _params(ch, groups)
            if MS_SEL_MZ in p and p[MS_SEL_MZ][0]:
                out["selected"].append(float(p[MS_SEL_MZ][0]))
            # Keep the ion position even when its charge or selected mass is absent.
            value = p[MS_CHARGE][0] if MS_CHARGE in p else None
            out["charges"].append(int(float(value)) if value else None)
        elif t == "activation":
            p = _params(ch, groups)
            for acc in (MS_CE, "MS:1000138"):
                if out["ce"] is None and acc in p and p[acc][0]:
                    out["ce"] = float(p[acc][0])
            out["activation"] = sorted(a for a in p if a not in ENERGY and a.startswith("MS:"))
    if len(out["charges"]) == 1:
        out["charge"] = out["charges"][0]  # Legacy single-ion field.
    return out


def _target_of(el, name: str, groups: dict) -> float | None:
    for ch in el:
        if _local(ch.tag) == name:
            for iw in ch.iter():
                if _local(iw.tag) == "isolationWindow":
                    p = _params(iw, groups)
                    if MS_ISO_TARGET in p and p[MS_ISO_TARGET][0]:
                        return float(p[MS_ISO_TARGET][0])
    return None


_ATTR = re.compile('="([^"]*[<>][^"]*)"')
_NOT_XML_CHAR = re.compile("[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff\ufffe\uffff]")


def read_mzml(path: Path) -> dict:
    """Spectra and chromatograms of an mzML (plain or indexed), as plain dicts. A file that is not well-formed XML
    because of characters outside the XML Char production is read from a copy with those characters replaced, and
    or `<`/`>` inside attribute values, and says so in `well_formed`."""
    try:
        out = _read_mzml(str(path))
        out["well_formed"] = True
        return out
    except ET.ParseError as e:
        first = str(e)
    text = _NOT_XML_CHAR.sub("?", path.read_text(encoding="utf-8", errors="surrogatepass"))
    text = _ATTR.sub(lambda m: '="' + m.group(1).replace("<", "&lt;").replace(">", "&gt;") + '"', text)
    with tempfile.NamedTemporaryFile("w", suffix=".mzML", delete=False, encoding="utf-8", errors="replace") as f:
        f.write(text)
    try:
        out = _read_mzml(f.name)
    finally:
        os.unlink(f.name)
    out["well_formed"] = False
    out["xml_error"] = first
    return out


def _read_mzml(path: str) -> dict:
    groups, spectra, chroms = {}, [], []
    for _ev, el in ET.iterparse(path, events=("end",)):
        t = _local(el.tag)
        if t == "referenceableParamGroup":
            groups[el.get("id")] = _params(el, groups)
        elif t == "spectrum":
            p = _params(el, groups)
            s = {"id": el.get("id"), "level": int(p[MS_LEVEL][0]) if MS_LEVEL in p else None, "polarity": _polarity(p),
                 "representation": "centroid" if MS_CENTROID in p else "profile" if MS_PROFILE in p else None,
                 "rt": None, "precursors": [], "terms": {}}
            for ch in el.iter():
                ct = _local(ch.tag)
                if ct == "scan" and s["rt"] is None:
                    q = _params(ch, groups)
                    if MS_RT in q:
                        try:
                            s["rt"] = _minutes(*q[MS_RT])
                        except ValueError as exc:
                            s["rt_error"] = str(exc)
                    s["terms"] = {k: float(q[k][0]) for k in ("MS:1000800", "MS:1000616") if k in q}  # resolving power, preset configuration
                elif ct == "precursor":
                    s["precursors"].append(_precursor(ch, groups))
            s.update(_default_arrays(el, groups, MS_MZ_ARR, "mz"))
            spectra.append(s)
            el.clear()
        elif t == "chromatogram":
            p = _params(el, groups)
            c = {"id": el.get("id"), "ms": bool({MS_SRM_CHROM, MS_SIM_CHROM} & p.keys()), "polarity": _polarity(p),
                 "q1": _target_of(el, "precursor", groups), "q3": _target_of(el, "product", groups)}
            c.update(_default_arrays(el, groups, MS_TIME_ARR, "time"))
            chroms.append(c)
            el.clear()
    return {"spectra": spectra, "chromatograms": chroms}
