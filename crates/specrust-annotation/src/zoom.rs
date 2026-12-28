//! Viewport zoom math ported from `ScreenshotView.qml` (`fitZoom`, `minZoom`,
//! `maxZoom`, `zoomToPercent`, `zoomIn`, `zoomOut`).

/// Upper zoom bound used by `maxZoom: Math.max(minZoom, 8)`.
pub const MAX_ZOOM: f64 = 8.0;

/// Zoom state of the viewer's `ScreenshotView`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomState {
    fit_zoom: f64,
    current_zoom: f64,
}

impl ZoomState {
    /// Creates the state with `currentZoom = fitZoom` (the initial scale).
    pub fn new(
        viewport_width: f64,
        viewport_height: f64,
        canvas_width: f64,
        canvas_height: f64,
    ) -> Self {
        let fit_zoom = (viewport_width / canvas_width).min(viewport_height / canvas_height);
        Self {
            fit_zoom,
            current_zoom: fit_zoom,
        }
    }

    /// Creates a state with explicit zoom values for tests/serialization.
    pub fn from_parts(fit_zoom: f64, current_zoom: f64) -> Self {
        Self {
            fit_zoom,
            current_zoom,
        }
    }

    pub fn fit_zoom(&self) -> f64 {
        self.fit_zoom
    }

    pub fn current_zoom(&self) -> f64 {
        self.current_zoom
    }

    /// `minZoom: Math.min(fitZoom, 1)`.
    pub fn min_zoom(&self) -> f64 {
        self.fit_zoom.min(1.0)
    }

    /// `maxZoom: Math.max(minZoom, 8)`.
    pub fn max_zoom(&self) -> f64 {
        self.min_zoom().max(MAX_ZOOM)
    }

    /// Sets current zoom clamped to `[minZoom, maxZoom]`.
    pub fn zoom_to(&mut self, percent: f64) {
        self.current_zoom = percent.clamp(self.min_zoom(), self.max_zoom());
    }

    /// `zoomIn()`: step 0.25 below 1, 0.5 below 2, otherwise 1.
    pub fn zoom_in(&mut self) {
        let step = if self.current_zoom < 1.0 {
            0.25
        } else if self.current_zoom < 2.0 {
            0.5
        } else {
            1.0
        };
        let target = self.current_zoom - (self.current_zoom % step) + step;
        self.zoom_to(target);
    }

    /// `zoomOut()`: inverse remainder alignment with step 0.25 up to 1,
    /// 0.5 up to 2, otherwise 1.
    pub fn zoom_out(&mut self) {
        let inverse_remainder = 1.0 - (self.current_zoom % 1.0);
        let step = if self.current_zoom <= 1.0 {
            0.25
        } else if self.current_zoom <= 2.0 {
            0.5
        } else {
            1.0
        };
        let target = self.current_zoom + (inverse_remainder % step) - step;
        self.zoom_to(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn fit_zoom_is_min_of_width_and_height_ratios() {
        let zoom = ZoomState::new(820.0, 620.0, 640.0, 400.0);
        assert!(near(
            zoom.fit_zoom(),
            (820.0_f64 / 640.0).min(620.0 / 400.0)
        ));
        assert!(near(zoom.current_zoom(), zoom.fit_zoom()));
        assert!(near(zoom.min_zoom(), 1.0)); // fit > 1
        assert!(near(zoom.max_zoom(), 8.0));
    }

    #[test]
    fn min_zoom_clamps_small_fit_and_max_zoom_keeps_eight() {
        let zoom = ZoomState::new(320.0, 200.0, 640.0, 400.0);
        assert!(near(zoom.fit_zoom(), 0.5));
        assert!(near(zoom.min_zoom(), 0.5));
        assert!(near(zoom.max_zoom(), 8.0));
        // Degenerate fit > 8 still yields max = fit (Math.max(minZoom, 8)).
        let huge = ZoomState::new(10000.0, 10000.0, 100.0, 100.0);
        assert!(near(huge.min_zoom(), 1.0));
        assert!(near(huge.max_zoom(), 8.0));
    }

    #[test]
    fn zoom_to_clamps_between_min_and_max() {
        let mut zoom = ZoomState::from_parts(0.5, 0.5);
        zoom.zoom_to(0.1);
        assert!(near(zoom.current_zoom(), 0.5));
        zoom.zoom_to(100.0);
        assert!(near(zoom.current_zoom(), 8.0));
        zoom.zoom_to(2.0);
        assert!(near(zoom.current_zoom(), 2.0));
    }

    #[test]
    fn zoom_in_steps_follow_qml_thresholds() {
        let mut zoom = ZoomState::from_parts(0.5, 0.5);
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 0.75));
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 1.0));
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 1.5));
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 2.0));
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 3.0));
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 4.0));
    }

    #[test]
    fn zoom_out_steps_follow_qml_thresholds() {
        let mut zoom = ZoomState::from_parts(0.5, 4.0);
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 3.0));
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 2.0));
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 1.5));
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 1.0));
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 0.75));
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 0.5));
    }

    #[test]
    fn zoom_in_and_out_respect_bounds() {
        let mut zoom = ZoomState::from_parts(0.5, 8.0);
        zoom.zoom_in();
        assert!(near(zoom.current_zoom(), 8.0));
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 7.0));

        let mut zoom = ZoomState::from_parts(0.5, 0.5);
        zoom.zoom_out();
        assert!(near(zoom.current_zoom(), 0.5));
    }
}
