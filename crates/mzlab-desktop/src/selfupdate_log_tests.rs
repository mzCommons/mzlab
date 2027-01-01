use super::*;

#[test]
fn log_omits_private_paths_from_failures_and_old_watcher_entries() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let file = dir.join(LOG);
    fs::write(
        &file,
        "1 watch 1 -> 2 (/home/Private/My App)\n2 1 restored and started\n",
    )
    .unwrap();
    log(
        dir,
        "install failed, nothing changed: cannot access C:\\Users\\Private\\app.exe",
    );
    log(dir, "mac install: new app in /Users/Private/My App");
    log(dir, "watch failed: /home/Private\n3 invented event");
    let text = fs::read_to_string(file).unwrap();
    assert!(!text.contains("Private") && !text.contains("invented"));
    assert!(text.contains("restored and started"));
    assert!(text.contains("install failed") && text.contains("watch failed"));
}

#[test]
fn log_keeps_recent_whole_lines_within_the_limit() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let file = dir.join(LOG);
    fs::write(
        &file,
        "1 old event\n".repeat(10000) + "2 guard started for 2\n",
    )
    .unwrap();
    log(dir, "2 started in 1.0 s: kept");
    let kept = fs::read_to_string(&file).unwrap();
    assert!(kept.len() <= 65536);
    assert!(kept.contains("guard started for 2\n"));
    assert!(kept.ends_with(": kept\n"));
    for _ in 0..160 {
        log(dir, &"x".repeat(500));
    }
    log(dir, &"λ".repeat(65536));
    log(dir, "2 restored and started");
    let text = fs::read_to_string(file).unwrap();
    assert!(text.len() <= 65536);
    assert!(text.ends_with("2 restored and started\n"));
    assert!(text
        .lines()
        .all(|line| line.split_once(' ').unwrap().0.parse::<u64>().is_ok()));
}
