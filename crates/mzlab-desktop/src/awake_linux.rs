//! Linux: each desktop has its own hold and a small program that keeps it while a command runs (`gnome-session-inhibit`, `kde-inhibit`; `systemd-inhibit` for the
//! others). The command here ends when its input closes: when the last job ends, and also when the app dies.

use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const WHY: &str = "A job is running";
/// Says that the hold is taken, then waits for the end of its input.
const WAIT: [&str; 3] = ["sh", "-c", "echo held; exec cat >/dev/null"];
/// A holder that says nothing for this long counts as refused.
const ANSWER: Duration = Duration::from_secs(5);

/// After a refusal the programs are not started again for this long.
const AGAIN: Duration = Duration::from_secs(60);

/// The holders to try, the one of the running desktop (`XDG_CURRENT_DESKTOP`) first.
fn holders(desktop: &str) -> Vec<Vec<&'static str>> {
    let d = desktop.to_lowercase();
    let mut all = Vec::new();
    if ["gnome", "unity", "cinnamon", "budgie"]
        .iter()
        .any(|n| d.contains(n))
    {
        all.push(vec![
            "gnome-session-inhibit",
            "--app-id",
            "mzlab",
            "--reason",
            WHY,
            "--inhibit",
            "suspend:idle",
        ]);
    }
    if d.contains("kde") {
        all.push(vec!["kde-inhibit", "--power"]);
    }
    all.push(vec![
        "systemd-inhibit",
        "--what=idle:sleep",
        "--who=mzLab",
        "--why",
        WHY,
        "--mode=block",
    ]);
    all
}

pub struct System {
    holders: Vec<Vec<&'static str>>,
    /// where the holders are looked for; the `PATH` of the app when none
    path: Option<std::ffi::OsString>,
    held: Option<Child>,
    refused: Option<Instant>,
}

impl Default for System {
    fn default() -> Self {
        System {
            holders: holders(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()),
            path: None,
            held: None,
            refused: None,
        }
    }
}

impl System {
    fn ask(&self, holder: &[&str]) -> Option<Child> {
        let mut c = crate::sys_command::system("/usr/bin/env");
        if let Some(p) = &self.path {
            c.env("PATH", p);
        }
        let mut child = c
            .args(holder)
            .args(WAIT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let out = child.stdout.take()?;
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(out).read_line(&mut line);
            let _ = tell.send(line == "held\n");
        });
        if told.recv_timeout(ANSWER) == Ok(true) {
            return Some(child);
        }
        let _ = child.kill(); // it may not listen to its input
        end(child);
        None
    }
}

/// Closes the input: the command ends, then the holder.
fn end(mut child: Child) {
    drop(child.stdin.take());
    std::thread::spawn(move || child.wait());
}

impl super::Hold for System {
    fn take(&mut self) -> bool {
        if self.refused.is_some_and(|t| t.elapsed() < AGAIN) {
            return false;
        }
        self.held = self.holders.iter().find_map(|h| self.ask(h));
        self.refused = self.held.is_none().then(Instant::now);
        self.held.is_some()
    }
    fn release(&mut self) {
        if let Some(c) = self.held.take() {
            end(c);
        }
    }
}

#[cfg(test)]
#[path = "awake_linux_tests.rs"]
mod tests;
