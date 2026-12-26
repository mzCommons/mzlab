//! The hold follows the job count with a fake system: taken once for any number of jobs, released at 0, asked again after a refusal, dropped with the guard.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Fake {
    calls: Rc<RefCell<Vec<&'static str>>>,
    refuse: Rc<RefCell<bool>>,
}

impl Hold for Fake {
    fn take(&mut self) -> bool {
        if *self.refuse.borrow() {
            return false;
        }
        self.calls.borrow_mut().push("take");
        true
    }
    fn release(&mut self) {
        self.calls.borrow_mut().push("release");
    }
}

#[test]
fn one_hold_for_nested_jobs_released_when_the_last_one_ends() {
    let f = Fake::default();
    let calls = f.calls.clone();
    let mut a = Awake::new(f);
    assert_eq!(a.step(0), None);
    assert_eq!(a.step(1), Some(Change::Taken));
    assert_eq!(a.step(3), None);
    assert_eq!(a.step(1), None);
    assert!(a.held());
    assert_eq!(a.step(0), Some(Change::Released));
    assert!(!a.held());
    assert_eq!(*calls.borrow(), ["take", "release"]);
}

#[test]
fn a_refused_hold_is_told_once_and_asked_again_and_a_dropped_guard_lets_go() {
    let f = Fake::default();
    let (calls, refuse) = (f.calls.clone(), f.refuse.clone());
    *refuse.borrow_mut() = true;
    let mut a = Awake::new(f);
    assert_eq!(a.step(2), Some(Change::Refused));
    assert_eq!(a.step(2), None);
    assert_eq!(a.step(0), None);
    assert_eq!(a.step(1), Some(Change::Refused));
    *refuse.borrow_mut() = false;
    assert_eq!(a.step(2), Some(Change::Taken));
    drop(a);
    assert_eq!(*calls.borrow(), ["take", "release"]);
}
