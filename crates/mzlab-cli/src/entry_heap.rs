//! Gives freed memory back to the system (Linux, glibc): what a thread frees stays in its arena, so a program that lives on after a large job
//! (`mcp`, the desktop app) kept several times what it used. The other systems give the pages back by themselves.

/// Releases the pages that hold no allocation; the results do not change.
pub fn give_back() {
    // SAFETY: `malloc_trim` takes the lock of each arena and only releases pages that hold no allocation
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}
