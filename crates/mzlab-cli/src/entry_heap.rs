//! The memory of the process (Linux, glibc) of a program that lives on, `mcp` or the desktop app: it kept several times what it used. `few_arenas`
//! (the app's window): its threads share a few allocator pools instead of up to eight per core, so what one freed serves the next; not the one-shot
//! commands, whose conversions run up to a tenth slower with it. `give_back`: what is free goes back once a large job is over.

/// Pools of the allocator: one per core, from 2 to 8.
#[cfg(any(all(target_os = "linux", target_env = "gnu"), test))]
fn arenas_for(cores: usize) -> usize {
    cores.clamp(2, 8)
}

/// Limits the pools before the first thread starts; the results do not change. A limit the user set (`MALLOC_ARENA_MAX`, `GLIBC_TUNABLES`) stays.
pub fn few_arenas() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let tuned = std::env::var_os("MALLOC_ARENA_MAX").is_some()
            || std::env::var_os("GLIBC_TUNABLES")
                .is_some_and(|v| v.to_string_lossy().contains("arena_max"));
        if tuned {
            return;
        }
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        // SAFETY: `mallopt` takes the allocator's lock and only sets how many pools it may make
        unsafe {
            libc::mallopt(libc::M_ARENA_MAX, arenas_for(cores) as libc::c_int);
        }
    }
}

/// Releases the pages that hold no allocation; the results do not change.
pub fn give_back() {
    // SAFETY: `malloc_trim` takes the lock of each arena and only releases pages that hold no allocation
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(test)]
#[path = "entry_heap_tests.rs"]
mod tests;
