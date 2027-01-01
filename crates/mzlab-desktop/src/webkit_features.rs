//! Linux only: WebKitGTK ships the Storage API (`navigator.storage`) and the origin private file system off by default, unlike Safari, so the page
//! said "this browser is too old" and its engine never started. They are turned on by name in the settings of the window's webview. The calls are
//! looked up at run time (WebKitGTK 2.42+), so an older library starts the app as before instead of refusing to load it.

use std::ffi::{c_char, c_int, c_void, CStr};
use webkit2gtk::glib::translate::ToGlibPtr;
use webkit2gtk::WebViewExt;

/// The features the page needs (`browser.js` `modern`, the OPFS of the files, the indexes and the flow results).
const WANTED: [&str; 4] = [
    "StorageAPI",
    "StorageAPIEstimate",
    "FileSystem",
    "FileSystemWritableStream",
];

/// The NVIDIA driver and WebKitGTK disagree on explicit sync: an empty window, or an end at the start on Wayland. This switch of the driver costs nothing;
/// a value of the user stands. The slower ones wait for a page that really ended (`view_lost_app.rs`). In `main`, before any thread.
/// First it limits the allocator pools (`few_arenas`), which only counts before the first thread.
pub fn before_window() {
    // the window lives on with its files: one allocator pool per core, not up to eight
    mzlab_cli::entry::heap::few_arenas();
    const SWITCH: &str = "__NV_DISABLE_EXPLICIT_SYNC";
    if std::env::var_os(SWITCH).is_none()
        && std::path::Path::new("/proc/driver/nvidia/version").exists()
    {
        // SAFETY: called while the program is still single-threaded
        unsafe { std::env::set_var(SWITCH, "1") };
    }
}

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// A symbol of the libraries already loaded (glibc `RTLD_DEFAULT` is the null handle), or None.
unsafe fn sym<T>(name: &CStr) -> Option<T> {
    let p = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr()) };
    (!p.is_null()).then(|| unsafe { std::mem::transmute_copy(&p) })
}

/// Turns the wanted features on and reloads the page if they changed anything; the names it turned on are logged on stderr.
pub fn enable(wv: &webkit2gtk::WebView) {
    let Some(settings) = wv.settings() else {
        return;
    };
    let s: *mut c_void =
        ToGlibPtr::<*mut webkit2gtk::ffi::WebKitSettings>::to_glib_none(&settings).0 as *mut c_void;
    type All = unsafe extern "C" fn() -> *mut c_void;
    type Len = unsafe extern "C" fn(*mut c_void) -> usize;
    type Get = unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void;
    type Id = unsafe extern "C" fn(*mut c_void) -> *const c_char;
    type IsOn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    type SetOn = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int);
    type Unref = unsafe extern "C" fn(*mut c_void);
    let mut turned = Vec::new();
    unsafe {
        let (Some(all), Some(len), Some(get), Some(id), Some(is_on), Some(set_on), Some(unref)) = (
            sym::<All>(c"webkit_settings_get_all_features"),
            sym::<Len>(c"webkit_feature_list_get_length"),
            sym::<Get>(c"webkit_feature_list_get"),
            sym::<Id>(c"webkit_feature_get_identifier"),
            sym::<IsOn>(c"webkit_settings_get_feature_enabled"),
            sym::<SetOn>(c"webkit_settings_set_feature_enabled"),
            sym::<Unref>(c"webkit_feature_list_unref"),
        ) else {
            mzlab_cli::stderr::put(format_args!(
                "mzlab: WebKitGTK older than 2.42: the storage features cannot be turned on\n"
            ));
            return;
        };
        let list = all();
        if list.is_null() {
            return;
        }
        for i in 0..len(list) {
            let f = get(list, i);
            let name = CStr::from_ptr(id(f)).to_string_lossy();
            if WANTED.contains(&name.as_ref()) && is_on(s, f) == 0 {
                set_on(s, f, 1);
                turned.push(name.into_owned());
            }
        }
        unref(list);
    }
    if !turned.is_empty() {
        mzlab_cli::stderr::put(format_args!(
            "mzlab: WebKitGTK features turned on: {}\n",
            turned.join(", ")
        ));
        wv.reload();
    }
}
