//! Where and how a new version gets in, for every way the app can be installed (issue #7488). Pure rules: the facts of this computer come from the
//! caller (`selfupdate_app.rs`), so each case is tested without installing anything.
//! In place: the `.app`, the AppImage, the Windows installer. `Package`: the `.deb`. `Zip`: the Windows portable program. `Move`: a Mac app that runs from
//! its disk image, or from the read-only place where macOS opens a downloaded app: the new version goes to the Applications folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The entry of the portable zip that is the program (desktop.yml makes the zip).
const PROGRAM: &str = "mzLab/mzlab.exe";
/// The most the program may inflate to; it is about 100 MB.
const PROGRAM_MAX: u64 = 1 << 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    InPlace,
    Package,
    Zip,
    Move,
}

/// The place of the new version. `asks`: the system will ask for a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub unit: PathBuf,
    pub way: Way,
    pub asks: bool,
}

/// What is known about this installation.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub macos: bool,
    pub windows: bool,
    /// the bundle type stamped by the bundler (`appimage`, `nsis`, `deb`, `""`)
    pub kind: &'static str,
    pub exe: PathBuf,
    pub appimage: Option<PathBuf>,
    pub portable: bool,
    /// the disk of the program takes no writing for anyone
    pub read_only: bool,
    /// this user can write the program and its folder
    pub writable: bool,
    /// the folder of the applications that this user can write (macOS)
    pub applications: Option<PathBuf>,
}

/// Why this copy cannot install a new version: the page says it in one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    /// a program that comes from no package of a release
    Build,
    /// a disk that nobody can write, and no other place to go
    ReadOnly,
}

impl No {
    pub fn key(self) -> &'static str {
        match self {
            No::Build => "build",
            No::ReadOnly => "readonly",
        }
    }
}

/// The `.app` that holds the program.
pub fn bundle_of(exe: &Path) -> Option<&Path> {
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
}

pub fn place(f: &Facts) -> Result<Place, No> {
    let at = |unit: PathBuf, way: Way, asks: bool| Ok(Place { unit, way, asks });
    if f.macos {
        let app = bundle_of(&f.exe).ok_or(No::Build)?;
        if !f.read_only {
            return at(app.to_path_buf(), Way::InPlace, !f.writable);
        }
        // a portable copy keeps to its stick: it never goes to the computer by itself
        let dest = f.applications.as_ref().filter(|_| !f.portable);
        return match (dest, app.file_name()) {
            (Some(d), Some(n)) => at(d.join(n), Way::Move, false),
            _ => Err(No::ReadOnly),
        };
    }
    if f.windows {
        return match (f.portable, f.kind) {
            (true, _) if f.read_only || !f.writable => Err(No::ReadOnly),
            (true, _) => at(f.exe.clone(), Way::Zip, false),
            (false, "nsis") => at(f.exe.clone(), Way::InPlace, false),
            _ => Err(No::Build),
        };
    }
    match (f.kind, &f.appimage) {
        ("appimage", Some(_)) if f.read_only => Err(No::ReadOnly),
        ("appimage", Some(img)) => at(img.clone(), Way::InPlace, !f.writable),
        ("deb", _) => at(f.exe.clone(), Way::Package, true),
        _ => Err(No::Build),
    }
}

impl Place {
    /// The entry of `latest.json`, where it is not the one the updater picks by itself.
    pub fn target(&self, arch: &str) -> Option<String> {
        match self.way {
            Way::Package => Some(format!("linux-{arch}-deb")),
            Way::Zip => Some(format!("windows-{arch}-portable")),
            _ => None,
        }
    }

    /// May the app do it with nobody asking: never with a password, nor by putting itself in a folder the user did not choose.
    pub fn alone(&self) -> bool {
        matches!(self.way, Way::InPlace | Way::Zip) && !self.asks
    }

    /// May a closing app do it: as `alone`, and not on a stick, which can be pulled out while the program is being written.
    pub fn at_close(&self, portable: bool) -> bool {
        self.way == Way::InPlace && !self.asks && !portable
    }

    /// What the page tells before the click: `password`, `move` or nothing.
    pub fn hint(&self) -> &'static str {
        match self.way {
            Way::Move => "move",
            _ if self.asks => "password",
            _ => "",
        }
    }
}

/// Can this user write in `dir`: tried with a file, because the permission bits do not tell the whole story (groups, access lists, locked disks).
pub fn can_write(dir: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".mzlab-write-")
        .tempfile_in(dir)
        .is_ok()
}

/// Is the disk of `p` mounted for reading only (a disk image, the place where macOS opens a downloaded app, a locked stick)?
#[cfg(unix)]
pub fn read_only(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
        return false;
    };
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `c` is a NUL-terminated path that lives through the call; `s` is read only when the call says it was filled
    unsafe {
        libc::statvfs(c.as_ptr(), s.as_mut_ptr()) == 0
            && s.assume_init().f_flag & libc::ST_RDONLY != 0
    }
}

#[cfg(not(unix))]
pub fn read_only(_p: &Path) -> bool {
    false
}

/// The program held by the portable zip, checked against the size and the CRC-32 of the zip.
pub fn program_of(zip: Vec<u8>) -> io::Result<Vec<u8>> {
    use mzlab_core::pack_read::FileSink;
    use mzlab_core::zipread;
    struct Mem(Vec<u8>);
    impl FileSink for Mem {
        fn exists(&mut self, _: &str) -> mzlab_core::error::Result<bool> {
            Ok(false)
        }
        fn begin(&mut self, _: &str) -> mzlab_core::error::Result<()> {
            Ok(())
        }
        fn write(&mut self, b: &[u8]) -> mzlab_core::error::Result<()> {
            self.0.extend_from_slice(b);
            Ok(())
        }
        fn end(&mut self, _: bool) -> mzlab_core::error::Result<()> {
            Ok(())
        }
    }
    let bad =
        |e: mzlab_core::error::Error| io::Error::new(io::ErrorKind::InvalidData, e.to_string());
    let (len, mut zip) = (zip.len() as u64, zip);
    let all = zipread::list(&mut zip, len).map_err(bad)?;
    let e = all
        .iter()
        .find(|e| e.name == PROGRAM && e.size <= PROGRAM_MAX)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no program in the zip"))?;
    let mut out = Mem(Vec::with_capacity(e.size as usize));
    zipread::extract(&mut zip, len, e, PROGRAM, &mut out).map_err(bad)?;
    if !out.0.starts_with(b"MZ") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a Windows program",
        ));
    }
    Ok(out.0)
}

/// The new AppImage in the update folder, ready to be copied over the old one with the password.
pub fn program_file(dir: &Path, program: &[u8]) -> io::Result<PathBuf> {
    if !program.starts_with(b"\x7fELF") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a Linux program",
        ));
    }
    stage(&dir.join("mzlab.AppImage"), program)
}

/// The new program beside the old one (`mzlab.exe.new`), whole and on the disk; the watcher puts it in place once the old one has ended.
pub fn stage(unit: &Path, program: &[u8]) -> io::Result<PathBuf> {
    let mut p = unit.to_path_buf().into_os_string();
    p.push(".new");
    let p = PathBuf::from(p);
    let written = fs::File::create(&p).and_then(|mut f| {
        io::Write::write_all(&mut f, program)?;
        f.sync_all()
    });
    if let Err(e) = written {
        let _ = fs::remove_file(&p);
        return Err(e);
    }
    Ok(p)
}

#[cfg(test)]
#[path = "selfupdate_place_tests.rs"]
mod tests;
