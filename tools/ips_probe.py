"""Scratch: the first crash reports of mzLab in short."""
import collections, json, sys
from pathlib import Path
kinds = collections.Counter()
for f in sorted((Path.home() / "Library/Logs/DiagnosticReports").glob("mzlab*.ips")):
    head, body = f.read_text(errors="replace").split("\n", 1)
    b = json.loads(body); img = b.get("usedImages", [])
    def names(frames): return [x.get("symbol") or f"{img[x['imageIndex']].get('name')}+{x.get('imageOffset')}" for x in frames]
    th = next((t for t in b["threads"] if t.get("triggered")), {"frames": []})
    k = json.dumps([b.get("exception"), b.get("termination", {}).get("indicator"), b.get("asi"), names(b.get("lastExceptionBacktrace", []))[:8], names(th["frames"])[:14]])
    kinds[k] += 1
for k, n in kinds.most_common(6): print(n, k[:2500], "\n")
