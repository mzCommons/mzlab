use super::*;

#[test]
fn the_page_comes_back_then_plain_then_the_app_says_so() {
    let (mut ends, t) = (Ends::new(), Instant::now());
    let after = |s| t + Duration::from_secs(s);
    assert_eq!(ends.page(t), Act::Reload);
    assert_eq!(ends.page(after(5)), Act::ReloadPlain);
    assert_eq!(ends.page(after(9)), Act::GiveUp);
}

#[test]
fn ends_far_apart_are_not_a_loop() {
    let (mut ends, t) = (Ends::new(), Instant::now());
    for n in 0..5 {
        assert_eq!(ends.page(t + SPAN * n), Act::Reload, "{n}");
    }
}

#[test]
fn a_young_app_is_not_started_again_and_again() {
    assert!(!restarts(Duration::from_secs(3)));
    assert!(restarts(YOUNG));
}
