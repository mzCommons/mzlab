use super::*;

/// What is kept lives while requests come and goes when none comes for the idle time; the next request makes it again.
#[test]
fn the_kept_reader_goes_when_nothing_is_asked() {
    let (tx, rx) = channel::<Sender<bool>>();
    let served = std::thread::spawn(move || {
        serve(
            &rx,
            Duration::from_millis(100),
            |say: Sender<bool>, held| {
                let _ = say.send(held.is_some());
                *held = Some(());
            },
        )
    });
    let ask = || {
        let (say, heard) = channel();
        tx.send(say).unwrap();
        heard.recv().unwrap()
    };
    assert!(!ask(), "nothing kept at first");
    assert!(ask(), "kept between two requests");
    std::thread::sleep(Duration::from_millis(600));
    assert!(!ask(), "dropped after the idle time");
    drop(tx);
    served.join().unwrap();
}
