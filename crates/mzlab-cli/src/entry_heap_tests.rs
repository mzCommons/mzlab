use super::*;

#[test]
fn one_pool_per_core_from_two_to_eight() {
    assert_eq!([1, 2, 4, 8, 32].map(arenas_for), [2, 2, 4, 8, 8]);
}

/// The pools glibc has made, from its own report (`<heap nr=`).
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn pools() -> usize {
    let (mut text, mut len) = (std::ptr::null_mut::<libc::c_char>(), 0usize);
    // SAFETY: a memory stream of glibc: it owns `text` until `fclose`, which leaves it to be freed here
    unsafe {
        let stream = libc::open_memstream(&mut text, &mut len);
        assert!(!stream.is_null());
        assert_eq!(libc::malloc_info(0, stream), 0);
        libc::fclose(stream);
        let bytes = std::slice::from_raw_parts(text.cast::<u8>(), len);
        let n = String::from_utf8_lossy(bytes).matches("<heap nr=").count();
        libc::free(text.cast());
        n
    }
}

/// In a process of its own: the limit holds for the whole process, and the pools of the other tests would count.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn threads_share_the_pools() {
    const ALONE: &str = "MZLAB_TEST_HEAP_ARENAS";
    if std::env::var_os(ALONE).is_none() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "entry::heap::tests::threads_share_the_pools",
                "--test-threads=1",
            ])
            .env(ALONE, "1")
            .env_remove("MALLOC_ARENA_MAX")
            .env_remove("GLIBC_TUNABLES")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        return;
    }
    few_arenas();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let all = std::sync::Barrier::new(32);
    std::thread::scope(|s| {
        for _ in 0..32 {
            s.spawn(|| {
                let block = vec![1u8; 4096];
                all.wait();
                assert_eq!(block.len(), 4096);
            });
        }
    });
    assert!(pools() <= arenas_for(cores), "{} pools", pools());
}
