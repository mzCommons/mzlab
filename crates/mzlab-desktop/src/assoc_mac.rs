//! macOS: the program that opens a kind of file, through Launch Services (the call the Finder uses for «Change All…»). The only `unsafe` of the feature:
//! four system calls and the release of the strings they hand back. A kind is touched only when its type is a dynamic one (`dyn.…`): no other program
//! declares it, so nothing else loses its files (a photo RAW has a real type and is never taken).

use std::ffi::{c_char, c_void, CStr, CString};

type CfRef = *const c_void;
const UTF8: u32 = 0x0800_0100;
const ROLES_ALL: u32 = 0xFFFF_FFFF;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: CfRef, s: *const c_char, enc: u32) -> CfRef;
    fn CFStringGetCString(s: CfRef, buf: *mut c_char, size: isize, enc: u32) -> u8;
    fn CFRelease(p: CfRef);
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn UTTypeCreatePreferredIdentifierForTag(class: CfRef, tag: CfRef, conforming: CfRef) -> CfRef;
    fn LSSetDefaultRoleHandlerForContentType(uti: CfRef, roles: u32, bundle: CfRef) -> i32;
    fn LSCopyDefaultRoleHandlerForContentType(uti: CfRef, roles: u32) -> CfRef;
}

/// An owned Core Foundation string, released when it goes out of scope.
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
        let mut buf = [0 as c_char; 512];
        // SAFETY: `self.0` is a live CFString, `buf` is writable for its whole length
        let ok = unsafe { CFStringGetCString(self.0, buf.as_mut_ptr(), buf.len() as isize, UTF8) };
        // SAFETY: on success the buffer holds a NUL-terminated string
        (ok != 0).then(|| {
            unsafe { CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        })
    }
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
    // SAFETY: both strings are live; a null `conforming` means any
    Cf::owned(unsafe { UTTypeCreatePreferredIdentifierForTag(class.0, tag.0, std::ptr::null()) })?
        .text()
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
