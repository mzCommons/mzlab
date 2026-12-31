//! A command told to end (Ctrl-C, `kill`, a closed terminal or window) takes its unfinished files away, then ends as it would have. Only the
//! CLI entry point installs this; a signal that the caller set to be ignored (`nohup`) stays ignored. `kill -9` cannot be caught.

#[cfg(unix)]
mod os {
    use std::sync::atomic::{AtomicI32, Ordering};

    static PIPE: AtomicI32 = AtomicI32::new(-1);

    extern "C" fn told(signal: libc::c_int) {
        // only `write`: the files are removed by the thread that reads the other end
        let b = signal as u8;
        // SAFETY: one byte of a local variable to a descriptor that stays open for the whole process.
        unsafe { libc::write(PIPE.load(Ordering::SeqCst), (&raw const b).cast(), 1) };
    }

    pub(super) fn install() {
        let mut ends = [0; 2];
        // SAFETY: `pipe` fills the two descriptors of the array.
        if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
            return;
        }
        let [read, write] = ends;
        for fd in ends {
            // SAFETY: a flag of a descriptor just made.
            unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        }
        PIPE.store(write, Ordering::SeqCst);
        let watching = std::thread::Builder::new()
            .name("interrupt".into())
            .spawn(move || end(read));
        if watching.is_err() {
            return;
        }
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            // SAFETY: the current action is read into a zeroed struct; the handler only writes to the pipe.
            unsafe {
                let mut now: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(signal, std::ptr::null(), &mut now) == 0
                    && now.sa_sigaction == libc::SIG_DFL
                {
                    libc::signal(signal, told as *const () as libc::sighandler_t);
                }
            }
        }
    }

    fn end(read: libc::c_int) {
        let mut b = 0u8;
        loop {
            // SAFETY: one byte into a local variable.
            let n = unsafe { libc::read(read, (&raw mut b).cast(), 1) };
            if n == 1 {
                break;
            }
            if n != -1 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
            {
                return;
            }
        }
        mzlab_core::partial::remove_all();
        let signal = libc::c_int::from(b);
        // SAFETY: the default action of the signal received, so the caller sees the same end as before.
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
            libc::_exit(128 + signal);
        }
    }
}

#[cfg(windows)]
mod os {
    type Handler = unsafe extern "system" fn(u32) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }

    /// Ctrl-C, Ctrl-Break, the window closed, log off, shutdown. 0: the next handler, in the end the one of the system, ends the process.
    unsafe extern "system" fn told(_: u32) -> i32 {
        mzlab_core::partial::remove_all();
        0
    }

    pub(super) fn install() {
        // SAFETY: the handler lives as long as the process and the system calls it on a thread of its own.
        unsafe { SetConsoleCtrlHandler(Some(told), 1) };
    }
}

/// Before `batch_interrupt::install`: a `flow batch` then takes Ctrl-C for itself and ends on its own.
pub(crate) fn install() {
    #[cfg(any(unix, windows))]
    os::install();
}
