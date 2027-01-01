//! Move the old Flow results out of temporary storage before the first run
//! uses the cache. A temporary volume may be on a different filesystem.

use std::{fs, io, path::Path};

pub fn migrate(old: &Path, cache: &Path) -> io::Result<()> {
    migrate_with(old, cache, |src, dst| fs::rename(src, dst))
}

pub(super) fn migrate_with(
    old: &Path,
    cache: &Path,
    rename: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let flow = cache.join("flow");
    if flow.try_exists()? {
        return Ok(());
    }
    let source = match old.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    if !source.is_dir() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    fs::create_dir_all(cache)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // The previous location may be in a shared temporary folder.
        if source.uid() != cache.metadata()?.uid() {
            return Ok(());
        }
    }
    match rename(old, &flow) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {}
        result => return result,
    }

    // Publish only a complete tree. Keep the original on the other volume
    // so even a failed copy or an interrupted upgrade cannot destroy it.
    let staging = tempfile::Builder::new()
        .prefix(".flow-")
        .tempdir_in(cache)?;
    copy_tree(old, staging.path())?;
    fs::rename(staging.path(), flow)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    for item in fs::read_dir(from)? {
        let item = item?;
        let target = to.join(item.file_name());
        let kind = item.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_tree(&item.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(item.path(), target)?;
        } else {
            // Never follow a link out of the old results folder.
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(())
}
