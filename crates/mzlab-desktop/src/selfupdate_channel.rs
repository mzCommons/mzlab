//! Which new versions this app takes: the releases, and with «Test builds» on (Settings, off by default) also the builds of `main` of the pre-release
//! `app-prebuilt`. A build of main is numbered `X.Y.Z-main.YYYYMMDDHHMM`, with X.Y.Z the patch after the version in the code (`tools/note_app_main.py`): so it is
//! newer than the release it follows and older than the next one, and a release always takes its user back to the releases. Same key, same check of the signed version.

use std::io;
use std::path::Path;

/// The manifest that `app-main.yml` attaches to the pre-release (name fixed in `tools/note_app_main.py`).
pub const BUILDS: &str =
    "https://github.com/mzCommons/mzlab/releases/download/app-prebuilt/mzLab-latest-update.json";
/// A file with this name in the update folder: the switch is on.
const ON: &str = "builds";
const MARK: &str = "-main.";

pub fn on(dir: &Path) -> bool {
    dir.join(ON).exists()
}

/// The page tells the switch at every check; the app that closes has no page to ask.
pub fn set(dir: &Path, wanted: bool) -> io::Result<()> {
    if wanted == on(dir) {
        return Ok(());
    }
    if wanted {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join(ON), "")
    } else {
        std::fs::remove_file(dir.join(ON))
    }
}

/// Where the builds are listed: beside the manifest of the local test server, when there is one.
pub fn source(test: Option<&str>) -> String {
    match test.and_then(|u| u.rsplit_once('/')) {
        Some((base, _)) => format!("{base}/builds.json"),
        None => BUILDS.to_string(),
    }
}

pub fn is_build(version: &str) -> bool {
    version.contains(MARK)
}

/// `X.Y.Z` and the time of the build; a release comes after every build of its own number.
fn order(version: &str) -> Option<([u64; 3], u64)> {
    let (core, at) = match version.split_once(MARK) {
        Some((core, at)) => (core, at.parse().ok()?),
        None => (version, u64::MAX),
    };
    let mut n = core.split('.').map(|p| p.parse::<u64>().ok());
    let out = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some((out, at))
}

/// The one to offer, of the newer release and the newer build found. An error counts only when neither was found.
pub fn choose<T, E>(
    release: Result<Option<T>, E>,
    build: Result<Option<T>, E>,
    version: impl Fn(&T) -> String,
) -> Result<Option<T>, E> {
    match (release, build) {
        (Ok(Some(r)), Ok(Some(b))) => Ok(Some(if order(&version(&b)) > order(&version(&r)) {
            b
        } else {
            r
        })),
        (_, Ok(Some(b))) => Ok(Some(b)),
        (Ok(None), Err(e)) => Err(e),
        (r, _) => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(
        r: Result<Option<&str>, i32>,
        b: Result<Option<&str>, i32>,
    ) -> Result<Option<String>, i32> {
        choose(
            r.map(|v| v.map(String::from)),
            b.map(|v| v.map(String::from)),
            |v| v.clone(),
        )
    }

    #[test]
    fn a_build_is_after_its_release_and_before_the_next() {
        let build = "4.0.1-main.203001020304";
        for (r, want) in [
            ("4.0.0", build),
            ("4.0.1", "4.0.1"),
            ("4.1.0", "4.1.0"),
            ("5.0.0", "5.0.0"),
        ] {
            assert_eq!(
                pick(Ok(Some(r)), Ok(Some(build))),
                Ok(Some(want.into())),
                "{r}"
            );
        }
        assert!(order("4.0.1-main.203001020305") > order(build));
        assert!(is_build(build) && !is_build("4.0.1") && !is_build("4.0.1-rc.1"));
        assert!(
            order("4.0.1-main.x").is_none() && order("4.0").is_none() && order("4.0.0.1").is_none()
        );
    }

    #[test]
    fn one_source_that_fails_does_not_hide_the_other() {
        assert_eq!(
            pick(Err(1), Ok(Some("4.0.1-main.1"))),
            Ok(Some("4.0.1-main.1".into()))
        );
        assert_eq!(pick(Ok(Some("4.0.0")), Err(2)), Ok(Some("4.0.0".into())));
        assert_eq!(pick(Ok(None), Err(2)), Err(2));
        assert_eq!(pick(Err(1), Ok(None)), Err(1));
        assert_eq!(pick(Ok(None), Ok(None)), Ok(None));
    }

    #[test]
    fn the_switch_is_a_file_and_the_test_server_has_its_own_list() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("selfupdate");
        assert!(!on(&dir));
        set(&dir, false).unwrap();
        set(&dir, true).unwrap();
        set(&dir, true).unwrap();
        assert!(on(&dir));
        set(&dir, false).unwrap();
        assert!(!on(&dir));
        assert_eq!(source(None), BUILDS);
        assert_eq!(
            source(Some("http://127.0.0.1:9/latest.json")),
            "http://127.0.0.1:9/builds.json"
        );
    }
}
