//! Webview glue of `export_saved` (feature `app`): the download handler and the command that shows the last saved file in the file manager.

use mzlab_desktop::export_saved as ex;
use tauri::{webview::DownloadEvent, App, Emitter, Manager, WebviewWindowBuilder, Wry};

/// Lets every download go to the Downloads folder under a free name and tells the page when it ended.
pub fn hook<'a>(win: WebviewWindowBuilder<'a, Wry, App>) -> WebviewWindowBuilder<'a, Wry, App> {
    win.on_download(|webview, event| {
        match event {
            DownloadEvent::Requested { url, destination } => {
                let suggested = destination
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let dirs = webview.app_handle().path();
                if let Some(dir) = ex::folder(dirs.download_dir().ok(), dirs.home_dir().ok()) {
                    *destination = ex::destination(&dir, &suggested);
                }
                ex::begin(url.as_str(), destination);
            }
            DownloadEvent::Finished { url, path, success } => {
                if let Some(p) = ex::take(url.as_str(), path) {
                    let ok = ex::saved_ok(success, &p);
                    let id = if ok { ex::remember(&p) } else { 0 };
                    let _ = webview.emit("export-saved", ex::payload(&p, ok, id));
                }
            }
            _ => {}
        }
        true
    })
}

/// Shows the saved export with this number in the system's file manager.
#[tauri::command]
pub fn export_reveal(id: u64) -> Result<(), String> {
    let p = ex::path_of(id).ok_or("unknown export")?;
    let (prog, args) = ex::reveal_command(&p);
    let mut c = mzlab_desktop::sys_command::system(prog);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for a in &args {
            c.raw_arg(a);
        }
    }
    #[cfg(not(windows))]
    c.args(args);
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}
