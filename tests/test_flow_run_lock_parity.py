"""The refusal of a second writer on a run folder is one key and one text on the three sides: the native lock (`flow_lock.rs`), the site's Web Lock (`flow-live-jobs.js`) and the
English catalog. The browser behaviour itself is proved by tests_e2e/e2e_flow_run_lock.py. Runs everywhere: reads sources only, so it never skips."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
KEY = "err.cli.run.busy"


def read(rel):
    return (ROOT / rel).read_text(encoding="utf-8")


def test_native_site_and_catalog_use_the_same_key():
    assert f'"{KEY}"' in read("crates/mzlab-cli/src/flow_lock.rs")
    jobs = read("flow/lazy/flow-live-jobs.js")
    assert f'"{KEY}"' in jobs and "ifAvailable: true" in jobs
    assert f'"{KEY}":' in read("mzlab/web/lang/en/errors-a-m.js")


def test_the_site_names_the_folder_like_the_native_path_param():
    jobs = read("flow/lazy/flow-live-jobs.js")
    assert 'params: { path: RUN_DIR }' in jobs and 'RUN_DIR = "mzlab/flow"' in jobs


def test_every_job_and_every_run_takes_the_lock():
    assert "guard(body)" in read("flow/lazy/flow-live-jobs.js")
    assert "F.liveJobs.guard(" in read("flow/lazy/flow-live.js")


def test_outputs_are_written_whole_in_the_worker():
    w = read("TP_Mine/files/feat-write.js")
    assert 'name + ".part"' in w and ".move(dir, name)" in w and "await writeWhole(" in read("TP_Mine/files/feat-worker.js")
