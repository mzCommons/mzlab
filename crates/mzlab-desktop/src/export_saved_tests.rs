use super::*;

#[test]
fn a_name_never_overwrites() {
    let have = ["a.png", "a (2).png", "noext", ".hid"];
    let taken = |n: &str| have.contains(&n);
    assert_eq!(free_name("b.png", taken), "b.png");
    assert_eq!(free_name("a.png", taken), "a (3).png");
    assert_eq!(free_name("noext", taken), "noext (2)");
    assert_eq!(free_name(".hid", taken), ".hid (2)");
}

/// A sample name can be longer than a file name may be: the export still gets a name the disk takes, with its extension.
#[test]
fn a_name_too_long_for_the_disk_is_cut_before_its_extension() {
    let long = format!("{}.png", "è".repeat(200));
    let n = free_name(&long, |_| false);
    assert!(n.len() <= NAME_MAX && n.ends_with("è.png"), "{n}");
    let second = free_name(&long, |x| x == n);
    assert!(
        second.len() < 255 && second.ends_with("è (2).png"),
        "{second}"
    );
}

/// Two exports in a row with one name: the first has not written its file yet.
#[test]
fn a_name_promised_to_a_running_download_is_taken() {
    let d = tempfile::tempdir().unwrap();
    let first = destination(d.path(), "two.png");
    begin("blob:two-1", &first);
    assert_eq!(
        destination(d.path(), "two.png"),
        d.path().join("two (2).png")
    );
    take("blob:two-1", None);
    assert_eq!(destination(d.path(), "two.png"), first);
}

#[test]
fn suggested_names_are_made_safe() {
    assert_eq!(clean_name("../../etc/passwd"), "passwd");
    assert_eq!(clean_name("C:\\x\\fig 1.svg"), "fig 1.svg");
    assert_eq!(clean_name("..."), "export");
    assert_eq!(clean_name(""), "export");
    assert_eq!(clean_name("a\nb.png"), "ab.png");
}

#[test]
fn destination_skips_files_on_disk() {
    let d = std::env::temp_dir().join(format!("mzlab-export-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("t.csv"), b"x").unwrap();
    assert_eq!(destination(&d, "t.csv"), d.join("t (2).csv"));
    assert_eq!(destination(&d, "u.csv"), d.join("u.csv"));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_page_gets_names_not_paths() {
    let p = payload(Path::new("/home/x/Downloads/fig.png"), true, 7);
    assert_eq!(p["name"], "fig.png");
    assert_eq!(p["folder"], "Downloads");
    assert_eq!(p["ok"], true);
    assert_eq!(p["id"], 7);
    assert!(!p.to_string().contains("/home"));
    let (prog, args) = reveal_command(Path::new("/a/b/c.png"));
    assert!(!prog.is_empty() && args.iter().any(|a| a.contains("c.png") || a == "/a/b"));
}

#[test]
fn a_finished_download_without_a_path_uses_the_noted_destination() {
    begin("blob:a", Path::new("/d/a.png"));
    begin("blob:b", Path::new("/d/b.png"));
    assert_eq!(take("blob:a", None), Some(PathBuf::from("/d/a.png")));
    assert_eq!(
        take("blob:b", Some(PathBuf::from("/d/b (x).png"))),
        Some(PathBuf::from("/d/b (x).png"))
    );
    assert_eq!(take("blob:a", None), None, "taken once");
}

#[test]
fn each_notice_reveals_its_own_file() {
    let a = remember(Path::new("/d/a.png"));
    let b = remember(Path::new("/d/b.png"));
    assert_ne!(a, b);
    assert_eq!(path_of(a), Some(PathBuf::from("/d/a.png")));
    assert_eq!(path_of(b), Some(PathBuf::from("/d/b.png")));
    assert_eq!(path_of(0), None);
}

#[test]
fn without_a_named_downloads_folder_the_home_folder_is_used() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let named = home.join("Scaricati");
    assert_eq!(folder(Some(named.clone()), Some(home.clone())), Some(named));
    assert_eq!(folder(None, Some(home.clone())), Some(home.clone()));
    let downloads = home.join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    assert_eq!(folder(None, Some(home)), Some(downloads));
    assert_eq!(folder(None, None), None);
}

#[test]
fn a_failed_download_cannot_reveal_a_partial_or_competing_item() {
    let dir = tempfile::tempdir().unwrap();
    let url = "blob:failed-export";
    for directory in [false, true] {
        let dest = destination(dir.path(), "plot.png");
        begin(url, &dest);
        if directory {
            std::fs::create_dir(&dest).unwrap();
        } else {
            std::fs::write(&dest, b"x").unwrap();
        }
        let notice = finished(url, None, false).unwrap();
        assert_eq!(notice["ok"], false);
        assert_eq!(notice["id"], 0);
        assert_eq!(take(url, None), None);
    }
    let next = destination(dir.path(), "plot.png");
    begin(url, &next);
    std::fs::write(&next, b"complete").unwrap();
    let notice = finished(url, None, true).unwrap();
    assert_eq!(notice["ok"], true);
    assert_eq!(path_of(notice["id"].as_u64().unwrap()), Some(next));
}
