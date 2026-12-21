"""Offline delivery checks use snapshots of issue, PR and claim evidence."""
import json

import pytest

from tools import delivery_check as check

SHA = "a" * 40


def page(*items):
    return {"nodes": list(items), "pageInfo": {"hasNextPage": False}}


def store(**claims):
    return {"target": {"file": {"object": {"text": json.dumps(claims), "isTruncated": False}}}}


@pytest.fixture
def snapshot():
    return {
        "issue": {"number": 8, "title": "[ONE] A task", "state": "CLOSED", "body": "",
                  "labels": page({"name": "agent:codex"})},
        "main": {"target": {"oid": "main-tip"}},
        "primary": store(),
        "secondary": None,
        "pullRequest": {"number": 9, "state": "MERGED", "body": "Queue IDs: ONE\nCloses #8",
                        "baseRefName": "main", "headRefName": "codex/task", "headRefOid": SHA,
                        "mergeCommit": {"oid": "squash"}, "files": page({"path": "tools/a.py"}),
                        "commits": page({"commit": {"oid": SHA, "statusCheckRollup": {"state": "SUCCESS"}}})},
    }


def report(data):
    return check.inspect(data, SHA, 100, lambda merge, main: (merge, main) == ("squash", "main-tip"))


def test_verified_merge_requires_ancestry(snapshot):
    assert report(snapshot)["verified_merge"]
    snapshot["main"]["target"]["oid"] = "different-tip"
    assert not report(snapshot)["verified_merge"]


def test_changed_head_even_with_success(snapshot):
    snapshot["pullRequest"]["headRefOid"] = "b" * 40
    assert "head changed or unavailable" in report(snapshot)["warnings"]


@pytest.mark.parametrize("ci", [None, "PENDING", "FAILURE"])
def test_failed_or_missing_checks(snapshot, ci):
    snapshot["pullRequest"]["commits"]["nodes"][0]["commit"]["statusCheckRollup"] = {"state": ci}
    assert not report(snapshot)["verified_merge"]


def test_partial_is_not_completion(snapshot):
    snapshot["pullRequest"]["body"] = "Queue IDs: ONE\nRefs #8\n```\nCloses #8\n```"
    assert "partial reference only" in report(snapshot)["warnings"]


def test_two_owners(snapshot):
    snapshot["issue"]["labels"]["nodes"].append({"name": "agent:claude"})
    assert "multiple issue owners" in report(snapshot)["warnings"]


def test_expired_reservation_and_scope(snapshot):
    snapshot["secondary"] = store(ONE={"branch": "codex/task", "owner": "Claude", "expires": 100, "paths": ["tools/b.py"]})
    warnings = report(snapshot)["warnings"]
    assert "ONE: expired reservation" in warnings
    assert "ONE: reservation after issue closure" in warnings
    assert "ONE: reservation owner mismatch" in warnings
    assert "ONE: files outside reservation" in warnings


def test_active_conflict_and_missing_scope(snapshot):
    snapshot["issue"]["state"] = snapshot["pullRequest"]["state"] = "OPEN"
    snapshot["primary"] = store(OTHER={"branch": "claude/task", "owner": "Claude", "expires": 101, "paths": ["tools"]})
    warnings = report(snapshot)["warnings"]
    assert "OTHER: overlapping reservation" in warnings
    assert "no current reservation (may be released after push)" in warnings


def test_records_only_genuine_unfinished_items(snapshot):
    del snapshot["pullRequest"]
    snapshot["issue"]["body"] = """- [ ] **COC-CONTACT**: blocked
- [ ] **ROOT** deferred: after the release
- [ ] task with follow-up #12
- [ ] self follow-up #8
- [x] done
<!-- - [ ] ignored -->
```
- [ ] example
```"""
    assert report(snapshot)["warnings"] == ["unfinished: **COC-CONTACT**: blocked", "unfinished: self follow-up #8"]


def test_incomplete_claim_store_is_not_a_pass(snapshot):
    snapshot["secondary"] = store()
    snapshot["secondary"]["target"]["file"]["object"]["isTruncated"] = True
    with pytest.raises(ValueError, match="claims unavailable"):
        report(snapshot)


def test_agent_branch_and_owner_must_agree_even_after_release(snapshot):
    snapshot["issue"]["labels"] = page({"name": "agent:claude"})
    assert "agent branch and issue owner differ" in report(snapshot)["warnings"]


def test_cli_read_only_issue_scan(snapshot, monkeypatch, capsys):
    import sys

    def read(query, **variables):
        assert "@include(if:false)" in query and "mutation" not in query
        assert variables["issue"] == 8
        return snapshot

    del snapshot["pullRequest"]
    monkeypatch.setattr(sys, "argv", ["delivery_check.py", "8"])
    monkeypatch.setattr(check.pr_digest, "github", read)
    check.main()
    assert not json.loads(capsys.readouterr().out)["verified_merge"]
