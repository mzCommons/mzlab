//! Tests of the window placing rules (`window_state.rs`): always filling the screen, a screen that went away, two screens.

use super::*;

fn screen(x: i32, y: i32, w: u32, h: u32, scale: f64) -> Screen {
    Screen {
        work: Rect { x, y, w, h },
        scale,
    }
}

fn saved(x: i32, y: i32, w: u32, h: u32) -> Saved {
    Saved {
        normal: Rect { x, y, w, h },
        scale: 1.0,
        maximized: false,
        fullscreen: false,
    }
}

#[test]
fn first_start_is_maximised_over_80_percent_centred_and_capped() {
    let p = place(None, &[screen(0, 0, 1920, 1040, 1.0)]).unwrap();
    assert_eq!(
        p.rect,
        Rect {
            x: 260,
            y: 104,
            w: 1400,
            h: 832
        }
    );
    assert!(
        p.maximized && !p.fullscreen,
        "the first start fills the screen"
    );
    // a very large screen: the cap of 1400 x 900
    let p = place(None, &[screen(0, 0, 3840, 2100, 1.0)]).unwrap();
    assert_eq!((p.rect.w, p.rect.h), (1400, 900));
}

#[test]
fn first_start_fits_a_small_laptop_screen() {
    // 1366 x 768 with a task bar: 80 % of the work area, all inside it
    let p = place(None, &[screen(0, 0, 1366, 728, 1.0)]).unwrap();
    assert_eq!((p.rect.w, p.rect.h), (1093, 582));
    assert_eq!((p.rect.x, p.rect.y), (136, 73));
    // a screen smaller than the minimum: the whole work area, never more
    let p = place(None, &[screen(0, 0, 480, 360, 1.0)]).unwrap();
    assert_eq!(
        p.rect,
        Rect {
            x: 0,
            y: 0,
            w: 480,
            h: 360
        }
    );
}

#[test]
fn first_start_counts_the_scale_of_the_screen() {
    // 2880 x 1800 physical at scale 2 is 1440 x 900 logical: 80 % = 1152 x 720 logical
    let p = place(None, &[screen(0, 50, 2880, 1700, 2.0)]).unwrap();
    assert_eq!((p.rect.w, p.rect.h), (2304, 1360));
    assert_eq!(p.scale, 2.0);
}

#[test]
fn a_saved_window_opens_maximised_and_keeps_its_rectangle_underneath() {
    let sv = saved(300, 200, 1000, 700);
    let p = place(Some(&sv), &[screen(0, 0, 1920, 1040, 1.0)]).unwrap();
    assert_eq!(p.rect, sv.normal);
    assert!(p.maximized && !p.fullscreen);
    // as tall as the work area and pushed down: it would hang off the bottom, so it is brought inside
    let sv = saved(0, 100, 1900, 1040);
    let p = place(Some(&sv), &[screen(0, 40, 1920, 1040, 1.0)]).unwrap();
    assert_eq!((p.rect.x, p.rect.y, p.rect.h), (0, 40, 1040));
}

#[test]
fn a_window_left_on_a_screen_that_went_away_comes_back() {
    // it was on a second screen on the right, now unplugged
    let sv = saved(2200, 150, 1200, 800);
    let p = place(Some(&sv), &[screen(0, 0, 1920, 1040, 1.0)]).unwrap();
    assert_eq!(
        p.rect,
        Rect {
            x: 720,
            y: 150,
            w: 1200,
            h: 800
        }
    );
    // the resolution went down: the size shrinks to the work area too
    let sv = saved(1800, 900, 1600, 1000);
    let p = place(Some(&sv), &[screen(0, 0, 1366, 728, 1.0)]).unwrap();
    assert_eq!(
        p.rect,
        Rect {
            x: 0,
            y: 0,
            w: 1366,
            h: 728
        }
    );
}

#[test]
fn never_smaller_than_the_minimum() {
    let sv = saved(100, 100, 300, 200);
    let p = place(Some(&sv), &[screen(0, 0, 1920, 1040, 1.0)]).unwrap();
    assert_eq!((p.rect.w, p.rect.h), (500, 400));
    assert_eq!((p.rect.x, p.rect.y), (100, 100));
}

#[test]
fn two_screens_the_window_stays_on_its_own() {
    let both = [
        screen(0, 0, 1920, 1040, 1.0),
        screen(1920, 0, 2560, 1400, 1.0),
    ];
    let sv = saved(2500, 300, 1300, 900);
    let p = place(Some(&sv), &both).unwrap();
    assert_eq!(p.rect, sv.normal);
    // a screen on the left has negative coordinates
    let left = [
        screen(0, 0, 1920, 1040, 1.0),
        screen(-1920, 0, 1920, 1040, 1.0),
    ];
    let sv = saved(-1500, 100, 1000, 700);
    let p = place(Some(&sv), &left).unwrap();
    assert_eq!(p.rect, sv.normal);
    // lost between the two (no screen shows it): the nearest one takes it
    let sv = saved(5000, 3000, 1000, 700);
    let p = place(Some(&sv), &both).unwrap();
    assert_eq!((p.rect.x, p.rect.y), (3480, 700));
}

#[test]
fn a_changed_scale_keeps_the_logical_size() {
    // saved at scale 2, the same screen now runs at scale 1
    let sv = Saved {
        scale: 2.0,
        ..saved(200, 200, 2000, 1400)
    };
    let p = place(Some(&sv), &[screen(0, 0, 1920, 1040, 1.0)]).unwrap();
    assert_eq!((p.rect.w, p.rect.h), (1000, 700));
    assert_eq!(p.scale, 1.0);
}

#[test]
fn closed_in_full_screen_comes_back_in_full_screen() {
    let sv = Saved {
        fullscreen: true,
        ..saved(300, 200, 1000, 700)
    };
    let p = place(Some(&sv), &[screen(0, 0, 1920, 1040, 1.0)]).unwrap();
    assert!(p.fullscreen && !p.maximized);
    assert_eq!(p.rect, sv.normal, "the normal size stays underneath");
}

#[test]
fn maximised_on_another_screen_opens_there_next_time() {
    let both = [
        screen(0, 0, 1920, 1040, 1.0),
        screen(1920, 0, 2560, 1400, 1.0),
    ];
    let old = saved(50, 60, 1100, 750);
    let moved = Seen {
        maximized: true,
        ..seen(1920, 0, 2560, 1400)
    };
    let got = note(Some(&old), &moved, &both).unwrap();
    assert_eq!(home(&got.normal, &both), Some(&both[1]));
    let p = place(Some(&got), &both).unwrap();
    assert!(p.maximized && p.rect.x >= 1920);
}

#[test]
fn no_screen_known_uses_the_saved_rectangle_or_nothing() {
    let sv = saved(10, 10, 1000, 700);
    assert_eq!(place(Some(&sv), &[]).unwrap().rect, sv.normal);
    assert!(place(None, &[]).is_none());
}

fn seen(x: i32, y: i32, w: u32, h: u32) -> Seen {
    Seen {
        rect: Rect { x, y, w, h },
        scale: 1.0,
        maximized: false,
        fullscreen: false,
        minimized: false,
    }
}

#[test]
fn a_normal_move_or_resize_is_noted() {
    let s = [screen(0, 0, 1920, 1040, 1.0)];
    let got = note(None, &seen(50, 60, 1100, 750), &s).unwrap();
    assert_eq!(got, saved(50, 60, 1100, 750));
}

#[test]
fn maximising_keeps_the_normal_rectangle() {
    let s = [screen(0, 0, 1920, 1040, 1.0)];
    let old = saved(50, 60, 1100, 750);
    let max = Seen {
        maximized: true,
        ..seen(0, 0, 1920, 1040)
    };
    let got = note(Some(&old), &max, &s).unwrap();
    assert!(got.maximized);
    assert_eq!(got.normal, old.normal);
    // the size arrives before the flag: still not taken as the normal size
    let got = note(Some(&old), &seen(0, 0, 1920, 1040), &s).unwrap();
    assert!(got.maximized);
    assert_eq!(got.normal, old.normal);
    // back to normal
    let got = note(Some(&got), &seen(50, 60, 1100, 750), &s).unwrap();
    assert_eq!(got, old);
}

#[test]
fn full_screen_and_minimised_keep_it_too() {
    let s = [screen(0, 0, 1920, 1040, 1.0)];
    let old = saved(50, 60, 1100, 750);
    let fs = Seen {
        fullscreen: true,
        ..seen(0, 0, 1920, 1080)
    };
    let got = note(Some(&old), &fs, &s).unwrap();
    assert!(got.fullscreen && !got.maximized);
    assert_eq!(got.normal, old.normal);
    let min = Seen {
        minimized: true,
        ..seen(0, 0, 160, 28)
    };
    assert_eq!(note(Some(&old), &min, &s), Some(old));
    assert_eq!(
        note(Some(&old), &seen(-32000, -32000, 160, 28), &s),
        Some(old)
    );
    // maximised at the very first run, nothing normal known yet: nothing to keep
    assert_eq!(note(None, &fs, &s), None);
}

#[test]
fn the_file_round_trips_and_a_damaged_one_is_ignored() {
    let dir = std::env::temp_dir().join(format!("mzlab-window-state-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(read(&dir), None);
    let sv = Saved {
        maximized: true,
        scale: 1.5,
        ..saved(-40, 70, 1234, 777)
    };
    write(&dir, &sv).unwrap();
    assert_eq!(read(&dir), Some(sv));
    std::fs::write(dir.join("window.json"), b"{\"normal\":").unwrap();
    assert_eq!(read(&dir), None);
    std::fs::write(
        dir.join("window.json"),
        br#"{"normal":{"x":0,"y":0,"w":0,"h":0},"scale":1.0,"maximized":false,"fullscreen":false}"#,
    )
    .unwrap();
    assert_eq!(read(&dir), None, "an empty rectangle is not a window");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_window_shifted_down_on_its_own_screen_does_not_fill_it() {
    // a Retina display with a menu bar above and a Dock below
    let s = screen(0, 66, 3024, 1758, 2.0);
    assert!(fills(&s.work, &s));
    let moved = |dx: i32, dy: i32| Rect {
        x: s.work.x + dx,
        y: s.work.y + dy,
        ..s.work
    };
    assert!(!fills(&moved(0, 120), &s), "off the bottom");
    assert!(!fills(&moved(0, -40), &s), "under the menu bar");
    assert!(!fills(&moved(60, 0), &s), "off the right edge");
    // the same 6 pixels are a hair at 200 % and a fault at 100 %
    assert!(fills(&moved(0, 6), &s));
    let low = screen(0, 66, 3024, 1758, 1.0);
    assert!(!fills(&moved(0, 6), &low));
}

#[test]
fn a_smaller_or_larger_window_does_not_fill_the_screen() {
    let s = screen(-1920, 0, 1920, 1040, 1.0);
    let r = |x, y, w, h| Rect { x, y, w, h };
    // the line kept for a hidden task bar, and a margin
    assert!(fills(&r(-1920, 0, 1920, 1039), &s));
    assert!(fills(&r(-1912, 8, 1904, 1024), &s));
    assert!(!fills(&r(-1900, 40, 1400, 900), &s));
    // the outer rectangle of a maximised window on Windows, with its unseen borders: never the one to compare
    assert!(!fills(&r(-1928, -8, 1936, 1056), &s));
    // the same size on the other screen
    assert!(!fills(&r(0, 0, 1920, 1040), &s));
}
