//! The whole of the process `main` of `mzlab-cli`, callable from another program: the desktop app runs it for `mzlab cli ...`
//! so the app and the CLI are one engine with one behaviour. A panic (the release profile aborts) still ends as an answer
//! with exit 7 and, under `--json`, one `error/1`, never a bare signal 134.

use std::ffi::OsString;

#[path = "entry_heap.rs"]
pub mod heap;
#[path = "batch_interrupt.rs"]
pub(crate) mod batch_interrupt;
#[path = "interrupt_clean.rs"]
mod interrupt_clean;

fn answer(o: &crate::Outcome) -> u8 {
    eprint!("{}", o.stderr);
    crate::error_text::write_stdout(o, &mut std::io::stdout().lock())
}

/// The desktop app calls this first: `mcp --config` then registers the app program with `cli` before the command.
pub fn via_app() {
    crate::cmd::mcp::via_app();
}

/// Runs the CLI on the arguments (without the program name) and returns the exit code.
pub fn run_os(raw: Vec<OsString>) -> u8 {
    // read as raw OS strings, after the hook is set below: a non-UTF-8 argument is an answer (exit 2), never a panic of `env::args`
    let args: Vec<String> = raw
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let for_panic = args.clone();
    std::panic::set_hook(Box::new(move |info| {
        let said = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let at = info
            .location()
            .map(|l| format!(" at {}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let code = answer(&crate::error_text::panic_outcome(
            &for_panic,
            &format!("{said}{at}"),
        ));
        std::process::exit(i32::from(code));
    }));
    // debug builds only: lets the process test of the hook panic on purpose
    if cfg!(debug_assertions) && std::env::var_os("MZLAB_TEST_PANIC").is_some() {
        panic!("panic on purpose");
    }
    if let Some(i) = raw.iter().position(|a| a.to_str().is_none()) {
        return answer(&crate::error_text::not_utf8_outcome(&args, i));
    }
    let args: Vec<String> = args
        .into_iter()
        .map(|a| crate::folder_cmd::named_run(&a).unwrap_or(a))
        .collect();
    // the alignment of a Flow run holds one file per sample
    mzlab_lettori::folder::allow_open_files();
    interrupt_clean::install();
    if !batch_interrupt::install(&args) {
        let o = crate::Outcome::fail("err.run.internal");
        return answer(&crate::contract::finish(&args, "flow batch", o));
    }
    let mut o = crate::execute(&args);
    // the hint of a loop of calls: stderr only, never stdout or the exit code
    if let Some(h) = crate::repeat_hint::hint(&args) {
        o.stderr.push_str(&h);
    }
    answer(&o)
}
