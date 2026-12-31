//! macOS: the program that opens a kind of file, through Launch Services (the call the Finder uses for «Change All…»). The only `unsafe` of the feature on a
//! Mac: system calls and the release of what they hand back. The Finder sees only the last extension, and a type can cover more than data: macOS itself
//! declares `.raw` as a photo, so turning Thermo on also takes the photos with that name (the page says so). `Info.plist` declares no type: a declared type
//! sets aside the program the person chose for the extension. The made-up types (`dyn.…`) that the system gives these files can be set like the others.

use crate::assoc::{offered, Kind, Seen, KINDS};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_void, CStr, CString};

type CfRef = *const c_void;
const UTF8: u32 = 0x0800_0100;
const ROLES_ALL: u32 = 0xFFFF_FFFF;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: CfRef, s: *const c_char, enc: u32) -> CfRef;
    fn CFStringGetCString(s: CfRef, buf: *mut c_char, size: isize, enc: u32) -> u8;
    fn CFRelease(p: CfRef);
    fn CFArrayGetCount(a: CfRef) -> isize;
    fn CFArrayGetValueAtIndex(a: CfRef, i: isize) -> CfRef;
    fn CFURLCopyLastPathComponent(url: CfRef) -> CfRef;
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn UTTypeCreatePreferredIdentifierForTag(class: CfRef, tag: CfRef, conforming: CfRef) -> CfRef;
    fn LSSetDefaultRoleHandlerForContentType(uti: CfRef, roles: u32, bundle: CfRef) -> i32;
    fn LSCopyDefaultRoleHandlerForContentType(uti: CfRef, roles: u32) -> CfRef;
    fn LSCopyAllRoleHandlersForContentType(uti: CfRef, roles: u32) -> CfRef;
    fn LSCopyApplicationURLsForBundleIdentifier(bundle: CfRef, error: *mut CfRef) -> CfRef;
}

/// An owned Core Foundation object, released when it goes out of scope.
struct Cf(CfRef);

impl Cf {
    fn new(s: &str) -> Option<Cf> {
        let c = CString::new(s).ok()?;
        // SAFETY: `c` is a valid NUL-terminated string for the duration of the call; the result is owned (Create rule) and null on failure
        let r = unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) };
        Cf::owned(r)
    }

    /// Null (no program opens the type) makes no `Cf`: `then_some(Cf(r))` built one and dropped it, and releasing null ends the app.
    fn owned(r: CfRef) -> Option<Cf> {
        (!r.is_null()).then(|| Cf(r))
    }

    fn text(&self) -> Option<String> {
        text_of(self.0)
    }
}

/// The text of a live CFString, borrowed.
fn text_of(s: CfRef) -> Option<String> {
    let mut buf = [0 as c_char; 512];
    // SAFETY: `s` is a live CFString, `buf` is writable for its whole length
    let ok = unsafe { CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) };
    // SAFETY: on success the buffer holds a NUL-terminated string
    (ok != 0).then(|| {
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    })
}

impl Drop for Cf {
    fn drop(&mut self) {
        // SAFETY: the string was created or copied by the calls above and is released once
        unsafe { CFRelease(self.0) }
    }
}

/// The type the system gives to files with this extension.
pub fn uti_of(ext: &str) -> Option<String> {
    let class = Cf::new("public.filename-extension")?;
    let tag = Cf::new(ext)?;
    // the type of a file, as the Finder sees it: without this the made-up type (`dyn.…`) is another one, which no program can be given
    let file = Cf::new("public.data")?;
    // SAFETY: the three strings are live for the call
    Cf::owned(unsafe { UTTypeCreatePreferredIdentifierForTag(class.0, tag.0, file.0) })?.text()
}

/// The bundle identifier of the program that opens the type now.
pub fn handler_of(uti: &str) -> Option<String> {
    let u = Cf::new(uti)?;
    // SAFETY: `u` is live; the answer is owned (Copy rule) or null
    Cf::owned(unsafe { LSCopyDefaultRoleHandlerForContentType(u.0, ROLES_ALL) })?.text()
}

/// Makes the program the default of the type (all roles). True when the system accepted it.
pub fn set_handler(uti: &str, bundle: &str) -> bool {
    let (Some(u), Some(b)) = (Cf::new(uti), Cf::new(bundle)) else {
        return false;
    };
    // SAFETY: both strings are live for the call
    unsafe { LSSetDefaultRoleHandlerForContentType(u.0, ROLES_ALL, b.0) == 0 }
}

/// The bundle identifiers of every program that opens the type.
fn handlers_of(uti: &str) -> Vec<String> {
    let Some(u) = Cf::new(uti) else {
        return Vec::new();
    };
    // SAFETY: `u` is live; the answer is an owned array of strings or null
    let Some(all) = Cf::owned(unsafe { LSCopyAllRoleHandlersForContentType(u.0, ROLES_ALL) })
    else {
        return Vec::new();
    };
    // SAFETY: `all` is a live array, read within its count; its strings are borrowed while it lives
    (0..unsafe { CFArrayGetCount(all.0) })
        .filter_map(|i| text_of(unsafe { CFArrayGetValueAtIndex(all.0, i) }))
        .collect()
}

/// The name of a program as the Finder shows it.
fn name_of(bundle: &str) -> Option<String> {
    let b = Cf::new(bundle)?;
    // SAFETY: `b` is live, no error is asked for; the answer is an owned array of URLs or null
    let urls =
        Cf::owned(unsafe { LSCopyApplicationURLsForBundleIdentifier(b.0, std::ptr::null_mut()) })?;
    // SAFETY: `urls` is live
    if unsafe { CFArrayGetCount(urls.0) } < 1 {
        return None;
    }
    // SAFETY: the first URL is borrowed while the array lives; the name is owned (Copy rule)
    let name = Cf::owned(unsafe { CFURLCopyLastPathComponent(CFArrayGetValueAtIndex(urls.0, 0)) })?;
    let name = name.text()?;
    Some(name.strip_suffix(".app").unwrap_or(&name).to_string())
}

/// Who opens each of `KINDS`.
pub fn seen(app_id: &str) -> Vec<Seen> {
    let one = |k: &Kind| {
        let who = uti_of(&k.ext()).and_then(|u| handler_of(&u));
        Seen {
            ours: who
                .as_deref()
                .is_some_and(|w| w.eq_ignore_ascii_case(app_id)),
            by: who.as_deref().and_then(name_of),
        }
    };
    KINDS.iter().map(one).collect()
}

/// Turns `kinds` on or off. Off gives a type to the program in `before`, else to another one that opens it; without any, mzLab keeps it (the page says so).
pub fn set(app_id: &str, kinds: &[&Kind], on: bool, before: &mut BTreeMap<String, String>) {
    let mut asked = Vec::new();
    for k in kinds.iter().filter(|k| offered("mac", k)) {
        let ext = k.ext();
        let Some(uti) = uti_of(&ext) else {
            continue;
        };
        let now = handler_of(&uti);
        let ours = |b: &String| b.eq_ignore_ascii_case(app_id);
        if now.as_ref().is_some_and(ours) == on {
            continue;
        }
        let to = if on {
            if let Some(other) = now {
                before.insert(ext, other);
            }
            Some(app_id.to_string())
        } else {
            let others = || handlers_of(&uti).into_iter().find(|b| !ours(b));
            // kept in `before`: the user can still say no to the system
            before
                .get(&ext)
                .cloned()
                .filter(|b| name_of(b).is_some())
                .or_else(others)
        };
        if let Some(to) = to.filter(|to| set_handler(&uti, to)) {
            asked.push((uti, to));
        }
    }
    settled(&asked);
}

/// The system can answer with the old program for a moment: waits for the new one of every type, at most a second and a half in all. From macOS 26.4 the user
/// must confirm each change in a window of the system: then the answer comes later, and the page reads it when it has the focus again.
fn settled(asked: &[(String, String)]) {
    let done = |(uti, bundle): &(String, String)| {
        handler_of(uti).is_some_and(|h| h.eq_ignore_ascii_case(bundle))
    };
    (0..15).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        asked.iter().all(done)
    });
}

#[cfg(test)]
#[path = "assoc_mac_tests.rs"]
mod tests;
