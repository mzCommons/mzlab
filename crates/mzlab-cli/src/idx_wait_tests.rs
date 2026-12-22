use super::*;
use std::sync::Mutex;

fn lines(quiet: Duration, steps: &[(usize, usize)]) -> Vec<String> {
    let got = Mutex::new(Vec::new());
    {
        let mut t = telling("big.mzML", quiet, |l| got.lock().unwrap().push(l));
        steps.iter().for_each(|&(d, n)| t(d, n));
    }
    got.into_inner().unwrap()
}

#[test]
fn a_long_build_says_the_share_read_and_then_that_it_writes() {
    // more bytes than 32 bits hold
    let total = 9_000_000_000u64 as usize;
    let got = lines(
        Duration::ZERO,
        &[(total / 4, total), (total / 2, total), (total, total)],
    );
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(
        got[0].contains("big.mzML") && got[0].contains("25 %"),
        "{}",
        got[0]
    );
    assert!(got[1].contains("50 %"), "{}", got[1]);
    assert!(
        got[2].contains("big.mzML") && got[2].contains("writing"),
        "{}",
        got[2]
    );
    assert!(got.iter().all(|l| !l.contains('{')), "{got:?}");
}

#[test]
fn a_short_build_says_nothing() {
    assert!(lines(QUIET, &[(0, 10), (5, 10), (10, 10)]).is_empty());
    assert!(lines(Duration::ZERO, &[(0, 0)]).is_empty());
}

#[test]
fn a_long_check_says_the_share_read_and_hands_on_every_byte() {
    let (mut said, mut back) = (Vec::new(), Vec::new());
    let data = [7u8; 1000];
    Checked {
        inner: std::io::Cursor::new(data).take(500),
        name: "big.raw".into(),
        total: 1000,
        done: 0,
        quiet: Duration::ZERO,
        last: Instant::now(),
        say: |l| said.push(l),
    }
    .read_to_end(&mut back)
    .unwrap();
    assert_eq!(back, data[..500]);
    let end = said.last().unwrap();
    assert!(end.contains("big.raw") && end.contains("50 %"), "{end}");
}

#[test]
fn only_the_folders_of_stopped_commands_go() {
    let tmp = tempfile::tempdir().unwrap();
    for d in [
        "mzlab-cli-11-index0",
        "mzlab-cli-22-index0",
        "mzlab-cli-x-index0",
        "other-11-index0",
    ] {
        std::fs::create_dir(tmp.path().join(d)).unwrap();
    }
    let old = SystemTime::now() - Duration::from_secs(3600);
    let file = tmp.path().join("mzlab-cli-11-index0/0.mzidx");
    std::fs::write(&file, b"x").unwrap();
    let left = || {
        let mut v: Vec<String> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    // written a moment ago: kept, whatever its process
    sweep_in(tmp.path(), |p| Some(p == 11));
    assert_eq!(left().len(), 4);
    for d in left() {
        std::fs::File::open(tmp.path().join(d))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(old)
        .unwrap();
    // an hour is not enough where the process cannot be asked
    sweep_in(tmp.path(), |_| None);
    assert_eq!(left().len(), 4);
    sweep_in(tmp.path(), |p| Some(p == 11));
    assert_eq!(
        left(),
        [
            "mzlab-cli-22-index0",
            "mzlab-cli-x-index0",
            "other-11-index0"
        ]
    );
}

#[test]
fn a_folder_goes_by_process_or_by_age() {
    let (hour, days) = (Duration::from_secs(3600), Duration::from_secs(200_000));
    assert!(stale(Some(true), hour) && stale(None, days));
    assert!(
        !stale(Some(false), days)
            && !stale(None, hour)
            && !stale(Some(true), Duration::from_secs(60))
    );
}
