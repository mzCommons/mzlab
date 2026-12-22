"""Independent synthetic reference checks for Flow report payloads.

Run with --cli PATH. Only use --allow-pending for a partial engine build.
No expected value is calculated from a Flow result.
"""
import argparse
import hashlib
import json
import math
import random
from pathlib import Path
from statistics import mean, median, stdev
import subprocess
import tempfile

IDS = "blank quality occurrence paired coverage emerging mixtures fingerprint campaigns follow_up libraries agreement".split()


def archive(name, scores):
    hits = [dict(key=k, spectrum=k, rank=i, score=v) for i, (k, v) in enumerate(scores.items(), 1)]
    profile = dict(identity="locked", preprocessing="raw", parameters="fixed")
    row = dict(row_uid="x", source_spectrum="spec", evidence="proof", level="L1", candidates=hits)
    return dict(fingerprint=name, profile=profile, rows=[row])


def settings(files):
    targets = {k: dict(row_uid=k, unit="ng/L") for k in "xy"}
    samples = {f["id"]: dict(site="one", period="year") for f in files}
    shared = dict(targets=targets, samples=samples)
    methods = {f["uid"]: f["method"] for f in files}
    rule = dict(version="rev", unit="ng/L", value=10, rule=dict(kind="absolute", uncertainty=1))
    return dict(blank={}, quality={}, occurrence=shared, mixtures=shared,
                campaigns=dict(shared, sources=dict(history="test")),
                coverage=dict(sources=dict(threshold="test"), thresholds=dict(x=dict(a=dict(water=rule)))),
                agreement=dict(first="a", second="b", file_methods=methods, sources=dict(methods="v"),
                               targets=dict(x=dict(unit="ng/L", rows=dict(a="x", b="x")))),
                libraries=dict(sources=dict(library_before="old", library_after="new"),
                               before=archive("old", {"u": 0.8, "v": 0.6}),
                               after=archive("new", {"u": 0.8, "v": 0.8})))


def fixture(blank, zero, shuffle):
    files = []

    def add(role, name, x, y, method="a", repeat=False):
        i = len(files) + 1
        filename = f"run-{i}"
        uid = hashlib.sha256(f"file_uid/1\0{filename}\0{name}".encode()).hexdigest()[:20]
        campaign = "old" if name in ("p", "q") else "new"
        sample = dict(file=filename, sha256="", injection_order=i, kind=role, time_unit="min",
                      time_confirmed=False, series="", replicate=1, istd=False, note="", compound="",
                      sample_id=name, matrix="water", batch="batch", reinjection=repeat,
                      extra=dict(method=method, instrument="test", aliquot=name, campaign=campaign))
        if role == "blank":
            sample["blank_kind"] = "solvent"
        files.append(dict(uid=uid, id=name, role=role, x=x, y=y, sample=sample, method=method, repeat=repeat))

    for name, x, y in [("p", 6, 7), ("q", 3, None), ("r", None, 5), ("s", 8, 9)]:
        add("sample", name, x, y)
    add("sample", "p", 99, 99, repeat=True)
    add("sample", "p", 5, 6, method="b")
    add("sample", "s", 7, 8, method="b")
    add("qc", "one", 0 if zero else 2, 4)
    add("qc", "two", 0 if zero else 4, 6)
    if blank is not None:
        add("blank", "background", blank, 1)
    if shuffle:
        random.Random(23).shuffle(files)
    return files


def quantity(f, k, excluded):
    value = f[k]
    factor = 1000 if f["method"] == "b" else 1
    limit = 2 if f["id"] in ("p", "q") else 5
    q = dict(unit="ug/L" if factor > 1 else "ng/L", method_version=f["method"], limit_source="test",
             kind="calibrated", approved=not excluded, validity="valid", dilution=1, lod=1 / factor,
             loq=limit / factor, cal_min=limit / factor, cal_max=200 / factor,
             censor="none" if value is not None else "below_detection")
    if value is not None:
        q["value"] = value / factor
    return q


def request(files, excluded):
    table = dict(schema="attrib/1", files=[dict(file=f["sample"]["file"], file_uid=f["uid"]) for f in files],
                 rows=[], measures=[])
    quantities = {}
    for i, k in enumerate("xy", 1):
        table["rows"].append(dict(id=i, row_uid=k, level="L1", evidence="proof"))
        cells = [dict(state="absent" if f[k] is None else "detected", area=f[k]) for f in files]
        table["measures"].append(dict(id=i, cells=cells))
        quantities[k] = {f["uid"]: quantity(f, k, excluded) for f in files if f["role"] == "sample"}
    return dict(schema="flow-report-input/1", reports=settings(files), quantities=quantities, attrib=table,
                provenance=dict(schema="prov/1", plan_sha256="synthetic"),
                samples=dict(schema="samples/1", samples=[f["sample"] for f in reversed(files)]))


def new_tie(archives):
    def tied(archive):
        scores = [hit["score"] for hit in archive["rows"][0]["candidates"]]
        return bool(scores) and scores.count(max(scores)) > 1
    return tied(archives["after"]) and not tied(archives["before"])


def paired(before, after):
    """A censored member does not contribute a point difference or ratio."""
    ids = sorted(before.keys() & after.keys())
    complete = [(before[k], after[k]) for k in ids if None not in (before[k], after[k])]
    differences = [y - x for x, y in complete]
    return dict(n=len(complete), unpaired=len(before.keys() ^ after.keys()),
                mean_difference=mean(differences) if differences else None,
                ratios=[y / x if x else None for x, y in complete])


def fingerprint(left, right):
    """Unscaled Euclidean reference on a complete, fixed feature set."""
    if left.keys() != right.keys() or any(None in (left[k], right[k]) for k in left):
        return None
    return math.dist([left[k] for k in sorted(left)], [right[k] for k in sorted(left)])


def profile_case(shuffle, incomplete):
    files = fixture(2, False, False)
    coordinates = iter([(1, 2), (2, 4), (3, 5), (4, 2), (5, 6), (6, 3)])
    points = {}
    for i, f in enumerate(files):
        s = f["sample"]
        s["group"] = "same"
        if f["role"] == "sample" and not f["repeat"]:
            f["id"] = s["sample_id"] = "p" if i == 0 else f"unit{i}"
            f["uid"] = hashlib.sha256(f"file_uid/1\0{s['file']}\0{f['id']}".encode()).hexdigest()[:20]
            f["method"] = s["extra"]["method"] = "a"
            s["extra"]["aliquot"] = f["id"]
            x, y = next(coordinates)
            points[f["uid"]] = dict(x=x, y=y)
            f["x"], f["y"] = 2 ** x, 2 ** y
        elif f["repeat"] or f["role"] == "blank":
            f["x"], f["y"] = 2, 4
        else:
            f["x"], f["y"] = 16, None if incomplete else 64
    if shuffle:
        random.Random(61).shuffle(files)
    data = request(files, False)
    data["reports"] = {"fingerprint": {}}
    return data, points


def profile_check(cli, shuffle, incomplete):
    data, points = profile_case(shuffle, incomplete)
    node = run(cli, data)["fingerprint"]
    if node.get("payload") is None:
        return None if node["status"] != "failed" else False
    p = node["payload"]
    scores = {s["file_uid"]: s for s in p["scores"] if s["fit_sample"]}
    if set(scores) != set(points) or p["status"] != "exploratory":
        return False
    if {r["row_uid"] for r in p["features"]} != {"x", "y"}:
        return False
    # Pairwise distances are invariant to PCA sign changes and axis swaps.
    for i, left in points.items():
        for j, right in points.items():
            distance = math.dist(scores[i]["scores"], scores[j]["scores"])
            if not math.isclose(distance, fingerprint(left, right), abs_tol=1e-8):
                return False
    first = scores[next(iter(points))]
    qc = first["nearest_qc"]
    return (same(first["nearest_repeat"]["distance"], 0.0)
            and same(first["nearest_blank"]["distance"], 0.0)
            and (qc is None if incomplete else same(qc["distance"], 5.0)))


def emerging(history):
    """Only acquired, comparable visits can establish absence."""
    hits = [i for i, observed in enumerate(history) if observed is True]
    first = min(hits, default=None)
    return dict(first=first, recurrence=max(0, len(hits) - 1),
                new=bool(first and all(x is False for x in history[:first])))


def history_case(values, shuffle, flag):
    files = fixture(2, False, False)[:3]
    order = ["spring", "summer", "fall"]
    mappings = []
    for f, value, campaign in zip(files, values, order):
        f["x"] = value
        f["sample"]["extra"]["campaign"] = campaign
        mappings.append(dict(track_id="unknown", row_uid="x", file_uid=f["uid"],
                             campaign=campaign, match="unique", evidence=["spectrum"],
                             aligned_rt_min=1, mz=float(len(order)), method_version="a",
                             sensitivity_version="current", drift=False, background=False))
    if flag == "method_change":
        mappings[-1]["method_version"] = "b"
    elif flag == "incomplete_history":
        mappings.pop(0)
    elif flag == "ambiguous_mapping":
        mappings[1]["alternatives"] = ["other"]
    elif flag:
        mappings[1][flag] = True
    if shuffle:
        files.reverse()
        mappings.append(mappings.pop(0))
    data = request(files, False)
    data["reports"] = {"emerging": dict(sources=dict(history="synthetic"),
                                        campaigns=order, mappings=mappings)}
    return data


def history_check(cli, shuffle, incomplete):
    cases = [([None, None, 2], "new"), ([3, None, 2], "recurring"),
             ([2, 2, 2], "persistent"), ([2, 3, 4], "rising"),
             ([2, None, None], "historical"), ([None, None, None], "not_detected")]
    flags = ["incomplete_history", "method_change", "ambiguous_mapping", "drift", "background"]
    for i, (values, status) in enumerate(cases):
        flag = flags[i % len(flags)] if incomplete else None
        data = history_case(values, shuffle, flag)
        node = run(cli, data)["emerging"]
        if node.get("payload") is None:
            return None if node["status"] != "failed" else False
        payload = node["payload"]
        track, = payload["tracks"]
        first = emerging([x is not None for x in values])["first"]
        campaign = None if incomplete or first is None else ["spring", "summer", "fall"][first]
        expected = "unassessable" if incomplete else status
        if (track["status"] != expected or track["first_detected"] != campaign
                or track["flags"] != ([flag] if flag else []) or track["carry_decision"] is not False):
            return False
        candidates = payload["review_candidates"]
        eligible = expected in {"new", "recurring", "persistent", "rising"}
        if [c["track_id"] for c in candidates] != (["unknown"] if eligible else []):
            return False
    return True


def follow_up(actions, resolved):
    """Count distinct open questions per feasible action, before cost weighting."""
    return {name: len(set(ids) - resolved) for name, ids, feasible in actions if feasible}


def paired_case(shuffle, incomplete):
    files = [f for f in fixture(2, False, False) if f["role"] == "sample"]
    for i, f in enumerate(files):
        s = f["sample"]
        f["id"] = s["sample_id"] = f"unit{i}"
        f["uid"] = hashlib.sha256(f"file_uid/1\0{s['file']}\0{f['id']}".encode()).hexdigest()[:20]
        s["extra"]["aliquot"] = f["id"]
        s["group"] = "before" if i % 2 == 0 else "after"
        s["extra"]["pair"] = str(i // 2)
        s["reinjection"] = f["repeat"] = False
        f["x"] = [0, 2, 4, 2 if incomplete else 6, 5, None if incomplete else 9, 9][i]
        f["y"] = [3, 3, 4, 5, 1, 1, 7][i]
    if shuffle:
        random.Random(37).shuffle(files)
    data = request(files, False)
    data["reports"] = {"paired": dict(reference="before", treatment="after")}
    return data


def plan_case(shuffle, empty):
    data = request(fixture(2, False, shuffle), False)
    a, b = [dict(row_uid=k, question="blank") for k in "xy"]

    def action(name, cost, covers, mode="dda"):
        return dict(id=name, cost=cost, action="blank", covers=covers, mode=mode, stock="vial")

    choices = [action("b", 1, [a]), action("a", 3, [a, a, b]), action("z", 2, [a, b]),
               action("wrong", 0, [b], "dia")]
    data["reports"] = {"follow_up": dict(mode="dda", questions=[a, b, a],
                                        aliquots=[dict(id="vial", count=0 if empty else 1)],
                                        candidates=choices[::-1] if shuffle else choices)}
    return data


def paired_check(cli, shuffle, incomplete):
    node = run(cli, paired_case(shuffle, incomplete))["paired"]
    if node.get("payload") is None:
        return None if node["status"] != "failed" else False
    rows = {r["row_uid"]: r for r in node["payload"]["rows"]}
    r = rows["x"]
    differences = [2, -2] if incomplete else [2, 2, 4]
    # Two-sided sign test. The second feature has one increase and two ties.
    p = 1.0 if incomplete else 2 / 2 ** len(differences)
    expected = [len(differences), 4 - len(differences), mean(differences),
                stdev(differences) / math.sqrt(len(differences)), p, min(1., 2 * p)]
    ratios = [v["ratio"] for v in sorted(r["pairs"], key=lambda v: v["pair"]) if not v["exclusion"]]
    return (same(expected, [r[k] for k in ("n", "unpaired", "mean_difference", "se", "p", "q")])
            and same([None, 0.5] if incomplete else [None, 1.5, 1.8], ratios)
            and rows["y"]["ties"] == 2 and rows["y"]["q"] == 1)


def plan_check(cli, shuffle, empty):
    node = run(cli, plan_case(shuffle, empty))["follow_up"]
    if node.get("payload") is None:
        return None if node["status"] != "failed" else False
    p = node["payload"]
    rejected = {r["id"]: r["reason"] for r in p["rejected"]}
    if not p["review_required"] or rejected.get("wrong") != "incompatible_mode":
        return False
    if empty:
        return (not p["ranked"] and len(p["uncovered"]) == 2
                and all(rejected.get(k) == "no_aliquot" for k in "abz"))
    # Both a and z cover two distinct questions. The cheaper one wins.
    return (not p["uncovered"] and len(p["ranked"]) == 1 and p["ranked"][0]["id"] == "z"
            and sorted(q["row_uid"] for q in p["ranked"][0]["new_questions"]) == ["x", "y"]
            and all(rejected.get(k) == "no_new_question" for k in "ab"))


def reference(files, excluded):
    primary = [f for f in files if f["role"] == "sample" and not f["repeat"] and f["method"] == "a"]
    values = [f["x"] for f in primary if f["x"] is not None]
    eligible = [] if excluded else primary
    qc = [f["x"] for f in files if f["role"] == "qc"]
    den = next((f["x"] for f in files if f["role"] == "blank"), None)
    out = {"blank": median(values) / den if den else None,
           "quality": 100 * stdev(qc) / mean(qc) if mean(qc) else None,
           "occurrence": [len(eligible), 0 if excluded else len(values), None if excluded else median(values)],
           "coverage": "inconclusive" if excluded or max(values) + 1 >= 10 else "below",
           "libraries": new_tie(settings(files)["libraries"])}
    a, b = ({f["id"] for f in eligible if f[k] is not None} for k in "xy")
    out["mixtures"] = [len(eligible), len(a & b), len(a) * len(b) / len(eligible) if eligible else None]
    other = {f["id"]: f["x"] for f in files if f["method"] == "b"}
    diffs = [f["x"] - other[f["id"]] for f in eligible if f["id"] in other]
    out["agreement"] = [len(diffs), mean(diffs) if diffs else None]
    common = max((2 if f["id"] in ("p", "q") else 5 for f in eligible), default=None)
    out["campaigns"] = [common]
    for name in ("old", "new"):
        cohort = [f for f in eligible if f["sample"]["extra"]["campaign"] == name]
        out["campaigns"].extend([len(cohort), sum(f["x"] is not None and f["x"] >= common for f in cohort)])
    return out


def observed(name, p, files):
    if name == "blank":
        groups = next(r["groups"] for r in p["rows"] if r["row_uid"] == "x")
        return next(g for g in groups if g["method"] == "a")["blanks"]["solvent"]["sample_to_blank"]
    if name == "quality":
        return next(g for g in p["series"] if g["row_uid"] == "x" and g["method"] == "a")["cv_pct"]
    if name == "occurrence":
        counts = p["targets"][0]["counts"]
        return [counts["detection_eligible"], counts["detected"], counts["median"]]
    if name == "coverage":
        uid = next(f["uid"] for f in files if f["id"] == "s" and f["method"] == "a")
        return next(r["decision"] for r in p["grid"] if r["row_uid"] == "x" and r["file_uid"] == uid)
    if name == "libraries":
        return p["rows"][0]["comparison"]["newly_ambiguous"]
    if name == "mixtures":
        pair = p["pairs"][0]
        g = next(iter(pair["strata"]), {})
        return [pair["eligible"], g.get("joint", 0), g.get("expected")]
    if name == "agreement":
        g = p["targets"]["x"]["strata"][0]
        return [g["quantitative_n"], g["bias"]]
    if name == "campaigns":
        g = next(s for s in p["targets"][0]["strata"] if s["method_version"] == "a")
        rates = {r["campaign"]: r["harmonized"] for r in g["rates"]}
        return [g["threshold"]] + [rates[c][k] for c in ("old", "new") for k in ("eligible", "positive")]
    raise KeyError(name)


def run(cli, data):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / "input.json").write_text(json.dumps(data), encoding="utf-8")
        subprocess.run([cli, "flow", "report", "--inputs", "input.json", "--out", "out.json"],
                       cwd=root, check=True, timeout=60)
        return {n["id"]: n for n in json.loads((root / "out.json").read_bytes())["nodes"]}


def same(a, b):
    if isinstance(a, list):
        return isinstance(b, list) and len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    if isinstance(a, float):
        return type(b) in (float, int) and math.isclose(a, b, rel_tol=1e-10, abs_tol=1e-12)
    return a == b


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--allow-pending", action="store_true")
    args = parser.parse_args()
    pending = set(IDS)
    errors = checks = 0
    missing = set()
    for blank, zero, shuffled in [(2, False, False), (2, False, True), (None, False, True), (0, True, True)]:
        files = fixture(blank, zero, shuffled)
        nodes = run(args.cli.resolve(), request(files, zero))
        for k, expected in reference(files, zero).items():
            node = nodes[k]
            if "payload" not in node and node["status"] != "failed":
                missing.add(k)
                continue
            pending.discard(k)
            checks += 1
            try:
                value = observed(k, node["payload"], files)
            except (KeyError, StopIteration, IndexError, TypeError) as exc:
                value = f"invalid payload: {exc!r}"
            if not same(expected, value):
                errors += 1
                print(k, dict(blank=blank, zero=zero, shuffled=shuffled), "expected", expected, "got", value)
    for name, check in [("fingerprint", profile_check), ("paired", paired_check), ("follow_up", plan_check),
                        ("emerging", history_check)]:
        for shuffled in (False, True):
            for incomplete in (False, True):
                try:
                    ok = check(args.cli.resolve(), shuffled, incomplete)
                except (KeyError, TypeError, ValueError, IndexError) as exc:
                    print(name, "invalid payload", repr(exc))
                    ok = False
                if ok is None:
                    missing.add(name)
                    continue
                pending.discard(name)
                checks += 1
                if not ok:
                    errors += 1
                    print(name, "mismatch", dict(shuffled=shuffled, incomplete=incomplete))
    pending.update(missing)
    print(checks, "checks,", errors, "differences. Pending:", sorted(pending))
    return int(bool(errors or (pending and not args.allow_pending)))


if __name__ == "__main__":
    raise SystemExit(main())
