"""tools/publish_channels.py against recorded answers (no network): what each channel says before and after a version is sent, and the one issue that tells it.
The workflows that call it: nothing is sent without its yes, and the job that writes issues sees no key."""
import json
import sys
import time
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import publish_channels as pc  # noqa: E402

ENV = {"AZURE_AD_TENANT_ID": "tenant", "AZURE_AD_APPLICATION_CLIENT_ID": "client", "AZURE_AD_APPLICATION_SECRET": "word"}
LIVE = {"lastPublishedApplicationSubmission": {"id": "1"}}
OPEN = {**LIVE, "pendingApplicationSubmission": {"id": "2"}}


def ask_store(*answers, sent=False):
    """The Store answers in this order after a good sign-in."""
    left = [(200, {"access_token": "t"}), *answers]
    return pc.store("APP", ENV, sent, call=lambda *a: left.pop(0), sleep=lambda s: None)["result"]


@pytest.mark.parametrize(("status", "result"), [("Certification", "later"), ("Publishing", "later"), ("PendingCommit", "open"), ("CertificationFailed", "open")])
def test_an_open_submission_stops_the_next_one(status, result):
    assert ask_store((200, OPEN), (200, {"status": status})) == result


def test_the_store_is_ready_only_when_the_app_is_live_and_nothing_is_open():
    assert ask_store((200, LIVE)) == "ready"
    assert ask_store((200, {})) == "not_live"
    assert ask_store((200, OPEN), (500, {})) == "error"
    assert ask_store((403, {})) == "key" and ask_store((0, {})) == "error"


def test_after_the_submission_the_answer_waits_for_the_store():
    assert ask_store((200, OPEN), (200, {"status": "CommitStarted"}), (200, OPEN), (200, {"status": "PreProcessing"}), sent=True) == "sent"
    assert ask_store((200, OPEN), (200, {"status": "CommitFailed"}), sent=True) == "refused"
    assert ask_store(*[(200, OPEN), (200, {"status": "PendingCommit"})] * 10, sent=True) == "error"


def test_an_expired_key_is_said_without_the_message_of_microsoft():
    body = {"error_codes": [7000222], "error_description": "expired for app client in tenant"}
    out = pc.store("APP", ENV, call=lambda *a: (401, body))
    assert out["result"] == "key" and "AADSTS7000222" in out["text"] and "client in" not in out["text"]


class Hub:
    """GitHub with the answers of `table` ((method, start of the path) -> answer) and a list of what was written."""

    def __init__(self, **table):
        self.table, self.sent = table, []

    def __call__(self, method, path, body=None):
        if method != "GET":
            self.sent.append((method, path, body))
        for name, reply in self.table.items():
            verb, _, end = name.partition("_")
            if verb == method and path.partition("?")[0].endswith(end.replace("__", "/")):
                return reply
        return 404, {}


FILES = {"a.yaml": "one", "b.yaml": "two", "c.yaml": "three"}
KNOWN = {"GET_mzLab": (200, []), "GET_pulls": (200, [])}
FORK = {"GET_user": (200, {"login": "someone"}), "GET_someone__winget-pkgs": (200, {"default_branch": "master"}), "GET_heads__master": (200, {"object": {"sha": "s0"}}),
        "POST_trees": (201, {"sha": "s1"}), "POST_commits": (201, {"sha": "s2"}), "POST_refs": (201, {})}


def test_winget_sends_the_three_files_on_a_branch_and_opens_the_pull_request():
    write = Hub(**FORK, POST_pulls=(201, {"html_url": "https://example/1"}))
    out = pc.winget("9.8.7", FILES, Hub(**KNOWN), write)
    assert out == {"result": "sent", "text": "Pull request: https://example/1"}
    tree, commit, ref, pull = (body for _, _, body in write.sent)
    assert tree["base_tree"] == "s0" and {e["path"]: e["content"] for e in tree["tree"]} == {f"{pc.FOLDER}/9.8.7/{n}": t for n, t in FILES.items()}
    assert commit["tree"] == "s1" and commit["parents"] == ["s0"] and ref == {"ref": "refs/heads/mzLab-9.8.7", "sha": "s2"}
    assert pull["head"] == "someone:mzLab-9.8.7" and pull["base"] == "master"


def test_winget_with_a_key_for_the_fork_only_gives_the_link():
    out = pc.winget("9.8.7", FILES, Hub(**KNOWN), Hub(**FORK, POST_pulls=(403, {})))
    assert out["result"] == "click" and "compare/master...someone:mzLab-9.8.7?expand=1" in out["text"]


def test_winget_writes_nothing_when_there_is_nothing_to_send():
    write = Hub(**FORK)
    assert pc.winget("9.8.7", FILES, Hub(), write)["result"] == "first"      # the package is not in winget yet
    assert pc.winget("9.8.7", FILES, Hub(**KNOWN, **{"GET_9.8.7": (200, [])}), write)["result"] == "already"
    assert pc.winget("9.8.7", FILES, Hub(**KNOWN))["result"] == "by_hand"
    assert pc.winget("9.8.7", FILES, Hub(GET_mzLab=(0, {})), write)["result"] == "error" and not write.sent
    assert pc.winget("9.8.7", FILES, Hub(**KNOWN), Hub(GET_user=(401, {})))["result"] == "key"
    assert pc.winget("9.8.7", FILES, Hub(**KNOWN), Hub(**{**FORK, "POST_trees": (403, {})}))["result"] == "key"


def test_winget_gets_one_version_a_week_and_one_at_a_time():
    write = Hub(**FORK)
    day = lambda n: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - n * 86400))  # noqa: E731
    review = {"GET_issues": (200, {"items": [{"title": f"New version: {pc.PACKAGE} version 9.8.6", "html_url": "https://example/6"}]})}
    recent, old = ({"GET_commits": (200, [{"commit": {"committer": {"date": day(n)}}}])} for n in (2, 8))
    out = pc.winget("9.8.7", FILES, Hub(**KNOWN, **review), write)
    assert out["result"] == "later" and "https://example/6" in out["text"]
    assert pc.winget("9.8.7", FILES, Hub(**KNOWN, **recent), write)["result"] == "later" and not write.sent
    write = Hub(**FORK, POST_pulls=(201, {"html_url": "u"}))
    assert pc.winget("9.8.7", FILES, Hub(**KNOWN, **old), write)["result"] == "sent"
    assert "later" in pc.QUIET


def test_one_issue_per_channel_opened_updated_and_closed():
    title = "winget: a release did not go out by itself"
    hub = Hub(GET_issues=(200, []))
    pc.notice("winget", "9.8.7", "key", "Why.", "https://example/run", hub)
    (method, path, body), = hub.sent
    assert (method, path, body["title"]) == ("POST", f"repos/{pc.REPO}/issues", title) and "Why." in body["body"] and "https://example/run" in body["body"]
    hub = Hub(GET_issues=(200, [{"number": 5, "title": title}, {"number": 6, "title": "other"}]))
    pc.notice("winget", "9.8.8", "failed", "", "https://example/run", hub)
    pc.notice("winget", "9.8.9", "sent", "Pull request: x", "", hub)
    assert [(m, p.rsplit("/issues/")[1]) for m, p, _ in hub.sent] == [("POST", "5/comments"), ("POST", "5/comments"), ("PATCH", "5")]
    hub = Hub(GET_issues=(200, []))
    for result in ("first", "sent"):
        pc.notice("winget", "9.8.7", result, "", "", hub)
    assert not hub.sent


def test_the_command_hands_the_answer_to_the_workflow(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(pc, "store", lambda *a: pc.answer("open", "two\nlines"))
    assert pc.main(["store", "--product", "APP"], {"GITHUB_OUTPUT": str(tmp_path / "out")}) == 0
    assert (tmp_path / "out").read_text() == "result=open\ntext=two lines\n"
    first, warning = capsys.readouterr().out.splitlines()
    assert json.loads(first)["result"] == "open" and warning == "::warning::two lines"


def workflow(name):
    return yaml.safe_load((ROOT / ".github" / "workflows" / f"{name}.yml").read_text(encoding="utf-8"))["jobs"]


def test_the_keys_and_the_right_to_write_issues_are_never_in_the_same_job():
    for name, senders in (("store", ["submit"]), ("packaging", ["winget-update"])):
        jobs = workflow(name)
        assert [k for k, j in jobs.items() if "stores" in str(j.get("environment"))] == senders
        assert [k for k, j in jobs.items() if (j.get("permissions") or {}).get("issues") == "write"] == ["notice"]
        assert "secrets." not in json.dumps(jobs["notice"])
    # a pull request never reaches the key of winget, and a failed check of the files sends nothing
    condition = workflow("packaging")["winget-update"]["if"]
    assert "github.event_name != 'pull_request'" in condition and "needs.winget.outputs.passed == 'true'" in condition


def test_the_release_starts_the_store_as_a_run_of_its_own():
    step, = [s for s in workflow("release")["bozza"]["steps"] if "store.yml" in s.get("run", "")]
    assert step["continue-on-error"] is True and "inputs.pubblica" in step["if"] and '--ref "$TAG"' in step["run"]
