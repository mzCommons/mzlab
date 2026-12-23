use super::{close_asks, must_hold, Hold};
#[test]
fn holds_only_a_user_quit_with_unsaved_work() {
    assert_eq!(must_hold(true, false, true, 1, 0, false), Hold::Drawing);
    assert_eq!(
        must_hold(false, false, true, 1, 0, false),
        Hold::No,
        "nothing unsaved"
    );
    assert_eq!(
        must_hold(true, true, true, 1, 0, false),
        Hold::No,
        "the user already answered"
    );
    assert_eq!(
        must_hold(true, false, false, 1, 0, false),
        Hold::No,
        "a coded exit (update restart) is never held"
    );
    assert_eq!(
        must_hold(true, false, true, 0, 0, false),
        Hold::No,
        "no window left to ask in"
    );
}
#[test]
fn a_running_job_is_asked_first_then_the_drawing() {
    assert_eq!(
        must_hold(false, false, true, 1, 2, false),
        Hold::Jobs,
        "a job alone"
    );
    assert_eq!(
        must_hold(true, false, true, 1, 2, false),
        Hold::Jobs,
        "a job and a drawing: the job first"
    );
    assert_eq!(
        must_hold(true, false, true, 1, 2, true),
        Hold::Drawing,
        "the job answered, the drawing follows"
    );
    assert_eq!(
        must_hold(false, false, true, 1, 2, true),
        Hold::No,
        "the job answered, nothing else to ask"
    );
    assert_eq!(
        must_hold(false, false, false, 1, 2, false),
        Hold::No,
        "a coded exit is never held"
    );
    assert_eq!(must_hold(false, true, true, 1, 2, false), Hold::No);
}
#[test]
fn the_close_button_of_the_last_window_asks_for_a_running_job() {
    assert!(close_asks(false, 1, 1, false));
    assert!(!close_asks(false, 1, 0, false), "nothing runs");
    assert!(!close_asks(false, 1, 1, true), "already answered");
    assert!(!close_asks(true, 1, 1, false), "the exit is confirmed");
    assert!(!close_asks(false, 2, 1, false), "another window stays open");
}
