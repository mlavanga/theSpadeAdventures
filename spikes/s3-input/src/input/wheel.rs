//! One zoom unit for mouse wheels, two-finger scrolling and pinches in every browser.
//!
//! The unit is the natural logarithm of the magnification, so equal steps feel equal at every distance and the sum of
//! many small events is the same as one large event. Positive values move the camera closer.

/// What one unit of a wheel delta stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WheelUnit {
    /// CSS pixels: trackpads, and in Chrome also mouse wheels
    Pixel,
    /// Lines of text: mouse wheels in Firefox
    Line,
    /// Whole pages: Firefox where the system scrolls page by page
    Page,
    /// Clicks of a mouse wheel: the "line" of native window systems
    Notch,
}

/// How strongly the wheel and the pointer move the camera. In the game these values belong in `assets/data/`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WheelTuning {
    /// CSS pixels of one click of a mouse wheel
    pub pixels_per_notch: f32,
    /// Firefox doubles the usual 3 lines
    pub lines_per_notch: f32,
    pub pages_per_notch: f32,
    /// Zoom of one click
    pub zoom_per_notch: f32,
    /// Largest delta of one pinch event. Fingers stay far below it; Ctrl with a mouse wheel looks like a pinch with a
    /// delta of a whole click and would jump without the limit.
    pub largest_pinch: f32,
}

impl Default for WheelTuning {
    fn default() -> Self {
        Self {
            pixels_per_notch: 120.0,
            lines_per_notch: 6.0,
            pages_per_notch: 1.0,
            zoom_per_notch: 0.14,
            largest_pinch: 30.0,
        }
    }
}

impl WheelTuning {
    /// Zoom asked for by one wheel event. `delta` grows when the page would scroll down.
    pub fn zoom(&self, delta: f32, unit: WheelUnit, pinch: bool) -> f32 {
        if pinch {
            // Browsers turn a pinch into wheel events with a delta of -100 times the logarithm of its scale
            return -delta.clamp(-self.largest_pinch, self.largest_pinch) / 100.0;
        }
        let per_notch = match unit {
            WheelUnit::Pixel => self.pixels_per_notch,
            WheelUnit::Line => self.lines_per_notch,
            WheelUnit::Page => self.pages_per_notch,
            WheelUnit::Notch => 1.0,
        };
        -delta / per_notch * self.zoom_per_notch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: WheelTuning = WheelTuning {
        pixels_per_notch: 120.0,
        lines_per_notch: 6.0,
        pages_per_notch: 1.0,
        zoom_per_notch: 0.14,
        largest_pinch: 30.0,
    };

    fn assert_close(left: f32, right: f32) {
        assert!((left - right).abs() < 1e-4, "{left} is not {right}");
    }

    #[test]
    fn a_click_of_the_wheel_zooms_by_the_same_amount_in_every_unit() {
        let clicks = [
            (120.0, WheelUnit::Pixel),
            (6.0, WheelUnit::Line),
            (1.0, WheelUnit::Page),
            (1.0, WheelUnit::Notch),
        ];
        for (delta, unit) in clicks {
            assert_close(TUNING.zoom(-delta, unit, false), 0.14);
            assert_close(TUNING.zoom(delta, unit, false), -0.14);
        }
    }

    #[test]
    fn many_small_scroll_events_add_up_to_one_large_one() {
        let fingers: f32 = (0..48).map(|_| TUNING.zoom(-2.5, WheelUnit::Pixel, false)).sum();
        assert_close(fingers, TUNING.zoom(-120.0, WheelUnit::Pixel, false));
    }

    /// Deltas of a pinch to 150 %, measured in Chrome 155: they add up to -100 ln 1.5.
    #[test]
    fn a_pinch_zooms_by_the_scale_of_the_fingers() {
        let deltas = [
            -3.062_6, -4.879, -4.879, -4.879, -4.879, -4.879, -4.879, -4.879, -3.590_4,
        ];
        let total: f32 = deltas.iter().sum();
        assert!((total + 100.0 * 1.5_f32.ln()).abs() < 0.3, "{total}");
        let zoom: f32 = deltas
            .iter()
            .map(|delta| TUNING.zoom(*delta, WheelUnit::Pixel, true))
            .sum();
        assert!((zoom.exp() - 1.5).abs() < 0.01, "{}", zoom.exp());
    }

    #[test]
    fn ctrl_with_a_mouse_wheel_does_not_jump() {
        assert_close(TUNING.zoom(-120.0, WheelUnit::Pixel, true), 0.3);
        assert_close(TUNING.zoom(120.0, WheelUnit::Pixel, true), -0.3);
    }

    #[test]
    fn a_horizontal_scroll_does_not_zoom() {
        assert_close(TUNING.zoom(0.0, WheelUnit::Pixel, false), 0.0);
    }
}
