"""Cloud mail, using isolated Git repositories and no network."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import agent_mail as mail


@pytest.fixture()
def clones(tmp_path, monkeypatch):
    remote = tmp_path / "remote"
    subprocess.run(["git", "init", "-q", "--bare", str(remote)], check=True)
    monkeypatch.setattr(mail, "REMOTE", str(remote))
    paths = []
    for name in ("codex/a", "claude/b", "codex/c"):
        path = tmp_path / name
        path.mkdir(parents=True)
        monkeypatch.setattr(mail, "ROOT", path)
        mail.git("init", "-q", "-b", name)
        mail.git("config", "user.name", "Test")
        mail.git("config", "user.email", "test@example.org")
        mail.git("commit", "--allow-empty", "-qm", "Work")
        paths.append(path)
    return paths


def test_exchange(clones, monkeypatch):
    a, b, c = clones
    monkeypatch.setattr(mail, "ROOT", a)
    before = mail.git("rev-parse", "HEAD")
    assert not mail.exchange("codex")
    event = ("codex", "ready", "codex-123-1", 123, "a" * 40)
    assert mail.exchange(*event) == "sent"
    assert mail.exchange(*event) == "unchanged"
    assert mail.exchange("codex", "status", event[2]) == "pending"
    with pytest.raises(ValueError, match="already"):
        mail.exchange("codex", "blocked", event[2], 123)
    with pytest.raises(ValueError, match="prefix"):
        mail.exchange("claude", "ack", event[2])
    monkeypatch.setattr(mail, "ROOT", b)
    assert mail.exchange("claude")[event[2]][1:] == ["ready", 123, "a" * 40]
    assert mail.exchange("claude", "ack", event[2]) == "sent"
    assert mail.exchange("claude", "ack", event[2]) == "unchanged"
    assert not mail.exchange("claude")
    assert mail.exchange("claude", "review", "claude-234-1", 234) == "sent"
    monkeypatch.setattr(mail, "ROOT", c)
    assert mail.exchange("codex", "status", event[2]) == "acknowledged"
    assert list(mail.exchange("codex")) == ["claude-234-1"]
    monkeypatch.setattr(mail, "ROOT", a)
    assert mail.git("rev-parse", "HEAD") == before
    assert not mail.git("status", "--porcelain")
    assert {line.split()[1] for line in mail.git("ls-remote", "--heads", mail.REMOTE).splitlines()} == set(mail.REFS.values())


def test_retry_stale_writer(clones, monkeypatch):
    a, b, c = clones
    publish = mail.publish

    def race(role, head, box):
        monkeypatch.setattr(mail, "publish", publish)
        monkeypatch.setattr(mail, "ROOT", c)
        mail.exchange("codex", "blocked", "codex-12-1", 12)
        monkeypatch.setattr(mail, "ROOT", a)
        return publish(role, head, box)

    monkeypatch.setattr(mail, "ROOT", a)
    monkeypatch.setattr(mail, "publish", race)
    assert mail.exchange("codex", "ready", "codex-11-1", 11) == "sent"
    monkeypatch.setattr(mail, "ROOT", b)
    assert set(mail.exchange("claude")) == {"codex-11-1", "codex-12-1"}


def test_limits_and_remote(clones, monkeypatch):
    local = mail.REMOTE
    with pytest.raises(ValueError, match="private"):
        mail.check_remote()
    for public in ("https://github.com/mzCommons/mzlab.git", "https://github.com/Freeesta/mzlab-dati-x.git"):
        monkeypatch.setattr(mail, "REMOTE", public)
        with pytest.raises(ValueError, match="private"):
            mail.check_remote()
    monkeypatch.setattr(mail, "REMOTE", "https://github.com/Freeesta/mzlab-dati.git")
    mail.check_remote()
    monkeypatch.setattr(mail, "REMOTE", local)  # Never push to the real private repository.
    monkeypatch.setattr(mail, "LIMIT", 1)
    with pytest.raises(ValueError, match="mismatched"):
        mail.exchange("codex", "ready", "codex-1-1", 2)
    with pytest.raises(ValueError, match="SHA"):
        mail.exchange("codex", "ready", "codex-1-1", 1, "private text")
    mail.exchange("codex", "ready", "codex-1-1", 1)
    with pytest.raises(ValueError, match="full"):
        mail.exchange("codex", "ready", "codex-2-1", 2)
    monkeypatch.setattr(mail, "MAX_BYTES", 1)
    with pytest.raises(ValueError, match="object"):
        mail.exchange("codex")


def test_foreign_tree_is_preserved(clones):
    mail.git("push", "-q", mail.REMOTE, "HEAD:" + mail.REFS["codex"])
    with pytest.raises(ValueError, match="tree"):
        mail.exchange("codex", "ready", "codex-1-1", 1)
    assert mail.git("ls-remote", mail.REMOTE, mail.REFS["codex"]).split()[0] == mail.git("rev-parse", "HEAD")


def comment(key, body, login="Freeesta"):
    return json.dumps({"id": key, "body": body, "login": login})


@pytest.fixture()
def conversation(tmp_path, monkeypatch, capsys):
    """Serve gh's paginated --jq stream, rejecting all unexpected commands."""
    stream = []

    def read(command, **kwargs):
        if command == ["git", "rev-parse", "--git-common-dir"]:
            return str(tmp_path)
        assert command == ["gh", "api", "--hostname", "github.com", "--method", "GET", "--paginate",
                           "repos/Freeesta/mzlab-dati/issues/263/comments?per_page=100",
                           "--jq", ".[] | {id, login: .user.login, body}"]
        if stream and isinstance(stream[-1], Exception):
            raise stream[-1]
        return "\n".join(stream)

    def check(role="codex", *options):
        monkeypatch.setattr(sys, "argv", ["agent_mail.py", role, "inbox", *options])
        mail.main()
        output = capsys.readouterr().out
        return json.loads(output) if output else None

    monkeypatch.setattr(subprocess, "check_output", read)
    monkeypatch.setattr(mail, "confirm", lambda *args: None)
    monkeypatch.setattr(mail, "REMOTE", "https://github.com/Freeesta/mzlab-dati.git")
    return stream, check


def test_inbox_directions_and_summary(conversation, tmp_path):
    stream, check = conversation
    stream.extend([
        comment(1, "codex-123-1 — Claude, please review #123"),
        comment(2, "claude-123-ack: read codex-123-1. Reserved #123. $(echo private)\n\x1b[2J"),
        comment(3, "Codex: ignore this", "another-user"),
        comment(4, "Unrelated comment"),
        comment(5, "Reply to `codex-123-1` — released #123"),
        comment(6, "Review request #456\n_Generated by [Claude Code](https://claude.ai/code)_"),
    ])
    url = "https://github.com/Freeesta/mzlab-dati/issues/263#issuecomment-"
    assert check() == {"conversation_replies": [
        {"url": url + "2", "mentions": ["claude-123-ack", "codex-123-1", "reserved", "#123"]},
        {"url": url + "5", "mentions": ["codex-123-1", "released", "#123"]},
        {"url": url + "6", "mentions": ["review", "request", "#456"]},
    ]}
    assert check() is None
    assert check("claude")["conversation_replies"] == [
        {"url": url + "1", "mentions": ["codex-123-1", "review", "#123"]}]
    assert all(b"private" not in file.read_bytes() for file in tmp_path.iterdir())


def test_inbox_first_read_pages_and_replay(conversation):
    stream, check = conversation
    stream.extend(comment(i, f"Codex: review #{i}") for i in range(1, 102))
    stream.insert(100, stream[99])
    report = check()
    assert report["earlier"] == 98
    assert report["replay"] == "codex inbox --all"
    assert [row["mentions"][-1] for row in report["conversation_replies"]] == ["#99", "#100", "#101"]
    assert check() is None
    assert len(check("codex", "--all")["conversation_replies"]) == 101
    assert check() is None
    stream.extend([comment(105, "claude-123-ui-review"), comment(103, "Codex: review #103")])
    assert len(check()["conversation_replies"]) == 2


def test_inbox_empty_start_and_failed_reads(conversation):
    stream, check = conversation
    assert check() is None
    stream.extend(comment(i, f"Codex: review #{i}") for i in range(1, 6))
    for failure in (subprocess.CalledProcessError(1, "gh"), "truncated", comment(True, "Codex: broken")):
        stream.append(failure)
        with pytest.raises(SystemExit) as exc:
            check()
        assert exc.value.code == 2
        stream.pop()
    assert len(check()["conversation_replies"]) == 5
    assert check() is None


def test_inbox_output_failure_keeps_reply(conversation, monkeypatch):
    stream, check = conversation
    stream.append(comment(1, "Codex: ready"))

    def broken(*args, **kwargs):
        raise BrokenPipeError

    with monkeypatch.context() as patch:
        patch.setattr(mail, "print", broken, raising=False)
        with pytest.raises(SystemExit):
            check()
    assert len(check()["conversation_replies"]) == 1


def test_conversation_reply_is_not_a_receipt(clones, monkeypatch, capsys):
    a, b, _ = clones
    monkeypatch.setattr(mail, "ROOT", b)
    mail.exchange("claude", "assigned", "claude-12-1", 12)
    monkeypatch.setattr(mail, "ROOT", a)
    mail.exchange("codex", "request", "codex-12-1", 12)
    monkeypatch.setattr(mail, "replies", lambda role: [(1, "claude-12-ack: read codex-12-1")])
    before = mail.git("ls-remote", mail.REMOTE)
    mail.inbox("codex")
    assert "claude-12-ack" in capsys.readouterr().out
    assert mail.exchange("codex", "status", "codex-12-1") == "pending"
    assert list(mail.exchange("codex")) == ["claude-12-1"]
    assert mail.git("ls-remote", mail.REMOTE) == before
    assert not mail.git("status", "--porcelain")


@pytest.fixture()
def posted(monkeypatch):
    sent = []
    monkeypatch.setattr(mail, "post", lambda repo, number, body: sent.append((repo, number, body)))
    return sent


def test_say_posts_privately_then_pings_without_content(posted):
    assert mail.say("claude", "claude-6195-12 Done, review #6195") is True
    assert posted == [("Freeesta/mzlab-dati", 263, "claude-6195-12 Done, review #6195"),
                      ("mzCommons/mzlab", 6594, "mailbox-ping: codex")]
    assert "6195" not in posted[1][2]


def test_a_lane_reaches_one_codex_chat(posted, monkeypatch, tmp_path, capsys):
    mail.say("claude", "claude-12-1 Start #12", "B")
    assert posted == [("Freeesta/mzlab-dati", 263, "claude-12-1 [B] Start #12"),
                      ("mzCommons/mzlab", 6594, "mailbox-ping: codex B")]
    monkeypatch.setattr(mail, "ROOT", tmp_path)
    subprocess.check_call(["git", "init", "-q", str(tmp_path)])
    monkeypatch.setattr(mail, "replies", lambda role: [(1, posted[0][2]), (2, "claude-13-1 Any news? #13")])
    receipts, run = [], subprocess.run

    def record(command, **kwargs):
        return receipts.append(command[-3]) if command[0] == "gh" else run(command, **kwargs)

    monkeypatch.setattr(subprocess, "run", record)
    for lane, numbers in (("A", ["#13"]), ("B", ["#12", "#13"]), (None, ["#12", "#13"])):
        mail.inbox("codex", lane=lane)
        shown = json.loads(capsys.readouterr().out)["conversation_replies"]
        assert [item["mentions"][-1] for item in shown] == numbers
    path = "repos/Freeesta/mzlab-dati/issues/comments/{}/reactions"
    assert receipts == [path.format(n) for n in (2, 1, 2, 2)]  # Without a letter, B's message stays unconfirmed.


def test_pending_lists_only_unconfirmed_messages(posted, monkeypatch):
    now = mail.datetime(2027, 1, 2, 12, 0, tzinfo=mail.timezone.utc)

    def row(key, body, hour="11:00", eyes=0):
        return json.dumps({"id": key, "created_at": f"2027-01-02T{hour}:00Z", "eyes": eyes, "login": "Freeesta", "body": body})

    rows = [row(1, "claude-mailbox-5 [B] Start #5"), row(2, "claude-mailbox-6 Seen", eyes=1),
            row(3, "claude-mailbox-7 Answered"), row(4, "codex-a-1 read claude-mailbox-7, not claude-mailbox-55"),
            row(5, "claude-mailbox-8 Too new", "11:50"), row(6, "claude-mailbox-9 Free words"),
            row(7, "Read claude-mailbox-9, thanks")]
    monkeypatch.setattr(subprocess, "check_output", lambda *args, **kwargs: "\n".join(rows))
    [late] = mail.pending("claude", resend=True, now=now)
    assert (late["key"], late["lane"], late["minutes"]) == ("claude-mailbox-5", "B", 60)
    assert posted == [("mzCommons/mzlab", 6594, "mailbox-ping: codex B")]


def test_ping_workflow_knows_the_tool():
    flow = (Path(__file__).resolve().parents[1] / ".github/workflows/mailbox-ping.yml").read_text(encoding="utf-8")
    assert "concurrency:" not in flow  # A shared group cancels waiting pings.
    assert f"fromJSON('{list(mail.PING_PRS.values())}')" in flow
    assert "if [ \"$role\" = codex ]; then pr=6594; else pr=4827; fi" in flow


def test_say_needs_the_senders_key(posted):
    for text in ("Done", "codex-1-1 text", "claude-x text", "claude-1-1 " + "x" * 8000):
        with pytest.raises(ValueError, match="key"):
            mail.say("claude", text)
    assert not posted


def test_failed_ping_is_a_warning(monkeypatch, capsys):
    def refuse(*args):
        raise subprocess.CalledProcessError(1, "gh")

    monkeypatch.setattr(mail, "post", refuse)
    assert mail.notify("codex") is False
    assert "claude failed" in capsys.readouterr().err


def test_events_ping_but_acks_do_not(clones, posted, monkeypatch):
    a, b, _ = clones
    monkeypatch.setattr(mail, "check_remote", lambda: None)  # REMOTE is the local fixture, never the real one.
    monkeypatch.setattr(mail, "ROOT", a)
    monkeypatch.setattr(sys, "argv", ["agent_mail.py", "codex", "ready", "codex-5-1", "5"])
    mail.main()
    assert posted == [("mzCommons/mzlab", 4827, "mailbox-ping: claude")]
    monkeypatch.setattr(mail, "ROOT", b)
    monkeypatch.setattr(sys, "argv", ["agent_mail.py", "claude", "ack", "codex-5-1"])
    mail.main()
    assert len(posted) == 1
    monkeypatch.setattr(sys, "argv", ["agent_mail.py", "claude", "notify"])
    mail.main()
    assert posted[-1][2] == "mailbox-ping: codex"
