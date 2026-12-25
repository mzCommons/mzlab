//! Shared: the files under a folder with their bytes.

use std::path::Path;

pub fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for e in std::fs::read_dir(dir).expect("folder") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            walk(base, &p, out);
        } else {
            let rel = p
                .strip_prefix(base)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/");
            out.retain(|(r, _)| *r != rel);
            out.push((rel, std::fs::read(&p).expect("file")));
        }
    }
}
