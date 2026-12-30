//! macOS: where the three window buttons (the traffic lights) go. The page draws the title bar, so it says on which line its controls are;
//! the numbers are here, the window side is `lights_mac.rs`.

/// From the left edge of the window to the first light, in points.
pub const LEFT: f64 = 24.0;
/// The line of the header until the page has measured its own.
pub const FIRST: f64 = 21.5;

/// The line the page asks for (CSS pixels under the top of the window) in points at the zoom of the page. None: not a line of a header.
pub fn line(css: f64, zoom: f64) -> Option<f64> {
    let y = css * zoom;
    (css.is_finite() && zoom.is_finite() && zoom > 0.0 && (8.0..=400.0).contains(&y)).then_some(y)
}

/// The height of the system's title bar with the lights in its middle: never lower than the lights.
pub fn bar(y: f64, light: f64) -> f64 {
    (2.0 * y).max(y + light / 2.0)
}

/// The left edge of the light number `i`, with the step the system gives them.
pub fn left(i: usize, step: f64) -> f64 {
    LEFT + i as f64 * step
}

/// Where the lights end, in CSS pixels of the page at its zoom: the header starts after it.
pub fn end(step: f64, light: f64, zoom: f64) -> f64 {
    (left(2, step) + light) / zoom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_follows_the_zoom_of_the_page() {
        assert_eq!(line(21.5, 1.0), Some(21.5));
        assert_eq!(line(20.0, 1.25), Some(25.0));
        assert_eq!(line(20.0, 0.5), Some(10.0));
        for (css, zoom) in [
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
            (-3.0, 1.0),
            (0.0, 1.0),
            (900.0, 1.0),
            (21.5, 0.0),
            (21.5, f64::NAN),
        ] {
            assert_eq!(line(css, zoom), None, "{css} at {zoom}");
        }
    }

    #[test]
    fn the_bar_holds_the_lights_in_its_middle() {
        assert_eq!(bar(21.5, 14.0), 43.0);
        // a line higher than half a light: the bar still covers them
        assert_eq!(bar(5.0, 14.0), 12.0);
    }

    #[test]
    fn the_header_starts_after_the_last_light() {
        assert_eq!(
            [left(0, 23.0), left(1, 23.0), left(2, 23.0)],
            [24.0, 47.0, 70.0]
        );
        assert_eq!(end(23.0, 14.0, 1.0), 84.0);
        assert_eq!(end(23.0, 14.0, 0.5), 168.0);
    }
}
