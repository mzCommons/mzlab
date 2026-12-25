//! An archive made from what a vendor folder holds, not from the folder itself (`AcqData/…` at the root), or from a folder that lost its suffix:
//! the files get back the `.d` or `.raw` folder that every reader looks for. At the root the folder takes the name of the archive.
use super::{safe, Entry};

/// The folder (as path parts) whose content a file tells, with its suffix: `AcqData/` is of an Agilent `.d`, `_FUNC001.DAT` of a Waters `.raw`.
fn told<'a>(parts: &'a [&'a str]) -> Option<(&'a [&'a str], &'static str)> {
    let (last, dirs) = parts.split_last()?;
    let has = |suffix: &str| {
        dirs.iter()
            .any(|d| d.to_ascii_lowercase().ends_with(suffix))
    };
    if has(".d") || has(".raw") || dirs.iter().any(|d| d.eq_ignore_ascii_case("__MACOSX")) {
        return None;
    }
    if let Some(i) = dirs.iter().position(|d| d.eq_ignore_ascii_case("AcqData")) {
        return Some((&dirs[..i], ".d"));
    }
    let l = last.to_ascii_lowercase();
    let number = l.strip_prefix("_func")?.strip_suffix(".dat")?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some((dirs, ".raw"))
}

/// The name of the archive without `.zip` and its folders.
fn stem(archive: &str) -> &str {
    let n = archive.rsplit(['/', '\\']).next().unwrap_or("");
    let n = match n.len().checked_sub(4) {
        Some(i) if n.is_char_boundary(i) && n[i..].eq_ignore_ascii_case(".zip") => &n[..i],
        _ => n,
    };
    if safe(n) {
        n
    } else {
        "run"
    }
}

/// `name` with `suffix`, once.
fn with(name: &str, suffix: &str) -> String {
    if name.to_ascii_lowercase().ends_with(suffix) {
        name.to_string()
    } else {
        format!("{name}{suffix}")
    }
}

/// Puts the entries of a folder without its suffix back under a folder that has it.
pub(super) fn mend(entries: &mut [Entry], archive: &str) {
    let mut found: Vec<(String, &'static str)> = Vec::new();
    for e in entries.iter() {
        let parts: Vec<&str> = e.name.split('/').collect();
        if let Some((folder, suffix)) = told(&parts) {
            let folder = folder.join("/");
            if !found.iter().any(|(f, _)| *f == folder) {
                found.push((folder, suffix));
            }
        }
    }
    for e in entries.iter_mut() {
        let new = found.iter().find_map(|(folder, suffix)| {
            if folder.is_empty() {
                return Some(format!("{}/{}", with(stem(archive), suffix), e.name));
            }
            let rest = e.name.strip_prefix(folder.as_str())?.strip_prefix('/')?;
            Some(format!("{folder}{suffix}/{rest}"))
        });
        if let Some(n) = new {
            e.name = n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mended(names: &[&str], archive: &str) -> Vec<String> {
        let mut v: Vec<Entry> = names
            .iter()
            .map(|n| Entry {
                name: n.to_string(),
                ..Entry::default()
            })
            .collect();
        mend(&mut v, archive);
        v.into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn the_content_of_a_folder_takes_the_name_of_the_archive() {
        let agilent = ["AcqData/MSScan.bin", "AcqData/m.m/a.xml", "desktop.ini"];
        for archive in ["S1.d.zip", "S1.ZIP", "/data/S1.zip", "C:\\data\\S1.d.zip"] {
            assert_eq!(
                mended(&agilent, archive),
                [
                    "S1.d/AcqData/MSScan.bin",
                    "S1.d/AcqData/m.m/a.xml",
                    "S1.d/desktop.ini"
                ],
                "{archive}"
            );
        }
        assert_eq!(
            mended(&["_FUNC001.DAT", "_HEADER.TXT"], "S1.raw.zip"),
            ["S1.raw/_FUNC001.DAT", "S1.raw/_HEADER.TXT"]
        );
        assert_eq!(mended(&["_func001.dat"], ""), ["run.raw/_func001.dat"]);
    }

    #[test]
    fn a_folder_without_its_suffix_gets_it() {
        assert_eq!(
            mended(
                &[
                    "x/A/AcqData/MSTS.xml",
                    "x/B/_FUNC012.DAT",
                    "x/B/_FUNCTNS.INF",
                    "x/note.txt"
                ],
                "set.zip"
            ),
            [
                "x/A.d/AcqData/MSTS.xml",
                "x/B.raw/_FUNC012.DAT",
                "x/B.raw/_FUNCTNS.INF",
                "x/note.txt"
            ]
        );
    }

    #[test]
    fn whole_folders_and_other_files_keep_their_names() {
        let v = [
            "S1.D/AcqData/MSScan.bin",
            "W.raw/_FUNC001.DAT",
            "run.mzML",
            "_FUNCTNS.INF",
            "__MACOSX/AcqData/._a",
            "_FUNCx.DAT",
        ];
        assert_eq!(mended(&v, "set.zip"), v);
    }
}
