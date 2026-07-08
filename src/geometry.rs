//! Pure geometry helpers for note placement and drag/resize math.

/// Minimum note size in px, so a note can never be resized to nothing.
pub const MIN_W: u32 = 120;
pub const MIN_H: u32 = 80;

/// Top-left (x, y) for a new note, cascading `step` px from `default`,
/// wrapping back to `default` every `wrap` notes so they don't march off-screen.
pub fn cascade_position(count: usize, default: (i32, i32), step: i32, wrap: usize) -> (i32, i32) {
    let n = (count % wrap.max(1)) as i32;
    (default.0 + n * step, default.1 + n * step)
}

/// New (left, top) margins while dragging: start + pointer delta, never negative.
pub fn drag_margins(start: (i32, i32), delta: (f32, f32)) -> (i32, i32) {
    (
        (start.0 + delta.0.round() as i32).max(0),
        (start.1 + delta.1.round() as i32).max(0),
    )
}

/// New (w, h) while resizing: start + pointer delta, clamped to MIN_W/MIN_H.
pub fn resize_dims(start: (u32, u32), delta: (f32, f32)) -> (u32, u32) {
    let w = (start.0 as f32 + delta.0).round().max(MIN_W as f32) as u32;
    let h = (start.1 as f32 + delta.1).round().max(MIN_H as f32) as u32;
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascade_offsets_then_wraps() {
        let d = (60, 60);
        assert_eq!(cascade_position(0, d, 28, 8), (60, 60));
        assert_eq!(cascade_position(1, d, 28, 8), (88, 88));
        // wraps back to the base after `wrap` steps
        assert_eq!(cascade_position(8, d, 28, 8), (60, 60));
    }

    #[test]
    fn drag_adds_delta_and_clamps_at_zero() {
        assert_eq!(drag_margins((100, 100), (15.4, -12.6)), (115, 87));
        assert_eq!(drag_margins((5, 5), (-40.0, -40.0)), (0, 0)); // never negative
    }

    #[test]
    fn resize_adds_delta_and_clamps_to_minimums() {
        assert_eq!(resize_dims((300, 240), (20.0, 10.0)), (320, 250));
        assert_eq!(resize_dims((130, 90), (-100.0, -100.0)), (MIN_W, MIN_H));
    }
}
