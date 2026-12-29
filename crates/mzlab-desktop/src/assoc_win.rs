//! Windows: the program that opens a kind of file, in the registry of the user. A type without a choice of the user is set here. Where the user has already
//! chosen a program, Windows keeps the choice sealed: the app then opens its own page in the Settings (`open_settings`) and the user confirms there.
//! The values agree with the installer (`windows/associations.nsh`): `<class>_backup` holds the program that had the type, `mzLab_choice` the choice
//! made here (`1` on, `0` off), which an update leaves as it is.

use crate::assoc::{Kind, Seen, KINDS};
use std::path::Path;

type Handle = isize;
const HKCU: Handle = 0x8000_0001_u32 as i32 as isize;
/// The types of the user over the ones of the machine.
const HKCR: Handle = 0x8000_0000_u32 as i32 as isize;
const REG_SZ: u32 = 1;
const RRF_RT_REG_SZ: u32 = 2;
/// ASSOCF_INIT_IGNOREUNKNOWN: a type of nobody has no program, instead of the window that asks for one.
const IGNORE_UNKNOWN: u32 = 0x400;
const EXECUTABLE: i32 = 2;
const FRIENDLY_NAME: i32 = 4;

const CLASSES: &str = "Software\\Classes\\";
const CHOICE: &str = "mzLab_choice";
/// Where the Settings page finds the types of mzLab; the uninstall removes it.
const CAPABILITIES: &str = "Software\\mzLab\\Capabilities";

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        key: Handle,
        sub: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn RegSetKeyValueW(
        key: Handle,
        sub: *const u16,
        name: *const u16,
        kind: u32,
        data: *const u16,
        size: u32,
    ) -> i32;
    fn RegDeleteKeyValueW(key: Handle, sub: *const u16, name: *const u16) -> i32;
}
#[link(name = "shlwapi")]
unsafe extern "system" {
    fn AssocQueryStringW(
        flags: u32,
        what: i32,
        assoc: *const u16,
        extra: *const u16,
        out: *mut u16,
        size: *mut u32,
    ) -> i32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHChangeNotify(event: i32, flags: u32, a: *const u8, b: *const u8);
    fn ShellExecuteW(
        window: isize,
        verb: *const u16,
        file: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *const u8, model: u32) -> i32;
    fn CoUninitialize();
}
unsafe extern "system" {
    fn GetCurrentApplicationUserModelId(len: *mut u32, id: *mut u16) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn text(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// A text value under HKEY_CURRENT_USER; the empty name is the default value of the key.
fn get(key: &str, name: &str) -> Option<String> {
    get_in(HKCU, key, name)
}

fn get_in(root: Handle, key: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = size_of_val(&buf) as u32;
    // SAFETY: both strings end with NUL, `buf` is writable for `size` bytes
    let rc = unsafe {
        RegGetValueW(
            root,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    (rc == 0).then(|| text(&buf))
}

fn put(key: &str, name: &str, value: &str) -> Result<(), String> {
    let v = wide(value);
    // SAFETY: the strings end with NUL, `v` is readable for the length given in bytes
    let rc = unsafe {
        RegSetKeyValueW(
            HKCU,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            v.as_ptr(),
            (v.len() * 2) as u32,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(rc).to_string())
    }
}

fn remove(key: &str, name: &str) {
    // SAFETY: both strings end with NUL; a value that is not there is no error for us
    unsafe { RegDeleteKeyValueW(HKCU, wide(key).as_ptr(), wide(name).as_ptr()) };
}

/// COM on this thread for as long as the value lives: the shell may need it to name a program, and the commands of the app run on threads without it.
struct Com(bool);

impl Com {
    fn new() -> Self {
        // SAFETY: a thread that already has COM answers with an error or a second count, which `drop` gives back
        Com(unsafe { CoInitializeEx(std::ptr::null(), 2) } >= 0)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: pairs with the call of `new` on the same thread
            unsafe { CoUninitialize() };
        }
    }
}

/// What Windows answers for `.ext`: the program it would start, or its name.
fn ask(ext: &str, what: i32) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: the extension ends with NUL, `buf` is writable for `size` characters
    let rc = unsafe {
        AssocQueryStringW(
            IGNORE_UNKNOWN,
            what,
            wide(&format!(".{ext}")).as_ptr(),
            std::ptr::null(),
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    (rc == 0).then(|| text(&buf)).filter(|t| !t.is_empty())
}

fn file_name(p: &str) -> String {
    p.rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The program file of a command of the registry (`"C:\\a b\\x.exe" "%1"`, with or without quotes).
fn program_of(command: &str) -> Option<String> {
    let c = command.trim_start();
    if let Some((quoted, _)) = c.strip_prefix('"').and_then(|r| r.split_once('"')) {
        return Some(quoted.to_string());
    }
    let end = c.to_ascii_lowercase().find(".exe")? + 4;
    c.get(..end).map(str::to_string)
}

/// The program that the default value of `.ext` names. Windows does not start it while another one is new in the "Open with" list (it asks the user first,
/// seen in CI), but the type is still of that program.
fn named(ext: &str) -> Option<String> {
    let class = get_in(HKCR, &format!(".{ext}"), "").filter(|c| !c.is_empty())?;
    let command = get_in(HKCR, &format!("{class}\\shell\\open\\command"), "")?;
    program_of(&command).map(|p| file_name(&p))
}

/// Who opens `.ext`. `exe`: this program, or any installed copy of it with the same file name.
pub fn seen_one(ext: &str, exe: &str) -> Seen {
    let _com = Com::new();
    let program = ask(ext, EXECUTABLE).unwrap_or_default();
    let ours = !program.is_empty() && file_name(&program) == file_name(exe);
    // the window that asks for a program is not one
    let nobody = file_name(&program) == "openwith.exe";
    // a program that Windows cannot name is still the one that opens the type
    let file = Some(file_name(&program)).filter(|f| !f.is_empty());
    Seen {
        ours,
        by: ask(ext, FRIENDLY_NAME)
            .or(file)
            .filter(|_| !nobody)
            .or_else(|| named(ext).filter(|f| *f != file_name(exe))),
    }
}

/// The class of a type of the installer, written here for a copy that no installer registered (the portable one) or whose program has moved.
fn ensure_class(class: &str, exe: &str) -> Result<(), String> {
    let key = format!("{CLASSES}{class}\\shell\\open\\command");
    if get(&key, "")
        .and_then(|c| program_of(&c))
        .is_some_and(|p| Path::new(&p).is_file())
    {
        return Ok(());
    }
    put(
        &format!("{CLASSES}{class}"),
        "",
        &format!("{class} data (mzLab)"),
    )?;
    put(
        &format!("{CLASSES}{class}\\DefaultIcon"),
        "",
        &format!("{exe},0"),
    )?;
    put(&key, "", &format!("\"{exe}\" \"%1\""))
}

/// Gives `.ext` to `class`, or back to the program that had it.
pub fn set_one(ext: &str, class: &str, exe: &str, on: bool) -> Result<(), String> {
    let (key, backup) = (format!("{CLASSES}.{ext}"), format!("{class}_backup"));
    let now = get(&key, "").unwrap_or_default();
    let list = format!("{key}\\OpenWithProgids");
    if on {
        ensure_class(class, exe)?;
        if now != class {
            put(&key, &backup, &now)?;
            put(&key, "", class)?;
        }
        put(&list, class, "")?;
    } else {
        remove(&list, class); // the only name of the list opens the type, also without the default value (seen in CI on Windows 11)
    }
    if !on && now == class {
        match get(&key, &backup).filter(|b| !b.is_empty() && b != class) {
            Some(b) => put(&key, "", &b)?,
            None => remove(&key, ""), // an empty value would hide the program of the whole machine
        }
    }
    put(&key, CHOICE, if on { "1" } else { "0" })
}

/// Windows reads the types again (SHCNE_ASSOCCHANGED, SHCNF_FLUSH).
fn tell() {
    // SAFETY: the event takes no items
    unsafe { SHChangeNotify(0x0800_0000, 0x1000, std::ptr::null(), std::ptr::null()) };
}

fn exe() -> Result<String, String> {
    let p = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().into_owned())
}

pub fn seen() -> Result<Vec<Seen>, String> {
    let exe = exe()?;
    let store = crate::msstore::store_install();
    let one = |k: &Kind| {
        let mut s = seen_one(&k.ext(), &exe);
        s.ours |= store && s.by.as_deref() == Some("mzLab");
        s
    };
    Ok(KINDS.iter().map(one).collect())
}

/// A Store install writes to a registry of its own, that Windows does not read for the types: nothing to do there but the Settings page.
pub fn set(kinds: &[&Kind], on: bool) -> Result<(), String> {
    if crate::msstore::store_install() {
        return Ok(());
    }
    let exe = exe()?;
    for k in kinds {
        set_one(&k.ext(), k.class, &exe, on)?;
    }
    tell();
    Ok(())
}

/// The name under which the Settings page knows this program.
fn page() -> Result<String, String> {
    if crate::msstore::store_install() {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` is writable for `len` characters
        let rc = unsafe { GetCurrentApplicationUserModelId(&mut len, buf.as_mut_ptr()) };
        return Ok(if rc == 0 {
            format!("?registeredAUMID={}", text(&buf))
        } else {
            String::new()
        });
    }
    let exe = exe()?;
    put(CAPABILITIES, "ApplicationName", "mzLab")?;
    put(
        CAPABILITIES,
        "ApplicationDescription",
        "Analysis of mass spectrometry data",
    )?;
    for k in &KINDS {
        ensure_class(k.class, &exe)?;
        put(
            &format!("{CAPABILITIES}\\FileAssociations"),
            &format!(".{}", k.ext()),
            k.class,
        )?;
    }
    put("Software\\RegisteredApplications", "mzLab", CAPABILITIES)?;
    tell();
    Ok("?registeredAppUser=mzLab".into())
}

/// The page of mzLab in the default apps of Windows 11; Windows 10 opens the general page.
pub fn open_settings() -> Result<(), String> {
    let link = wide(&format!("ms-settings:defaultapps{}", page()?));
    let null = std::ptr::null();
    // SAFETY: the strings end with NUL and live for the call; no window, no arguments
    let rc = unsafe { ShellExecuteW(0, wide("open").as_ptr(), link.as_ptr(), null, null, 1) };
    if rc > 32 {
        Ok(())
    } else {
        Err(format!("the Settings did not open ({rc})"))
    }
}

#[cfg(test)]
#[path = "assoc_win_tests.rs"]
mod tests;
