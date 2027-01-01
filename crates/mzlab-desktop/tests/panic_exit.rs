//! A panic in a side thread ends the whole app, also with `panic = "unwind"` (`src/panic_exit.rs`): the test starts itself again as a child.

const CHILD: &str = "MZLAB_TEST_PANIC_EXIT";

fn child(test: &str, kind: &str) -> std::process::Output {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(CHILD, kind)
        .output()
        .unwrap()
}

#[test]
fn a_panic_in_a_thread_ends_the_process_with_its_message() {
    if std::env::var_os(CHILD).is_some() {
        mzlab_desktop::panic_exit::install();
        // one message fixed in the code, or one built while running, which can hold a path of the user
        if std::env::var(CHILD).as_deref() == Ok("built") {
            let path = String::from("/srv/private-folder/Secret run.raw");
            let _ = std::thread::spawn(move || panic!("cannot read {path}")).join();
        }
        let _ = std::thread::spawn(|| panic!("on purpose")).join();
        std::process::exit(0); // reached only when the panic was swallowed
    }
    let out = child("a_panic_in_a_thread_ends_the_process_with_its_message", "1");
    assert!(!out.status.success(), "the panic was swallowed");
    assert!(String::from_utf8_lossy(&out.stderr).contains("on purpose"));
    let out = child(
        "a_panic_in_a_thread_ends_the_process_with_its_message",
        "built",
    );
    assert!(!out.status.success(), "the panic was swallowed");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("the engine stopped at ") && said.contains("panic_exit.rs:"),
        "{said}"
    );
    assert!(
        !said.contains("Secret run") && !said.contains("private-folder"),
        "{said}"
    );
}
