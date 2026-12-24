//! A panic in a side thread ends the whole app, also with `panic = "unwind"` (`src/panic_exit.rs`): the test starts itself again as a child.

const CHILD: &str = "MZLAB_TEST_PANIC_EXIT";

#[test]
fn a_panic_in_a_thread_ends_the_process_with_its_message() {
    if std::env::var_os(CHILD).is_some() {
        mzlab_desktop::panic_exit::install();
        let _ = std::thread::spawn(|| panic!("on purpose")).join();
        std::process::exit(0); // reached only when the panic was swallowed
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_panic_in_a_thread_ends_the_process_with_its_message",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(!out.status.success(), "the panic was swallowed");
    assert!(String::from_utf8_lossy(&out.stderr).contains("on purpose"));
}
