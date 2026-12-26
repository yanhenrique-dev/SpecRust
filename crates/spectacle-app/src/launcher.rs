//! Port of `SpectacleCore` delay animation + Unity Launcher progress updates
//! (`SYS-15`). Pure state machine; the UI/main maps updates to the D-Bus
//! `com.canonical.Unity.LauncherEntry.Update` properties.
#![forbid(unsafe_code)]

#[derive(Debug, Clone, PartialEq)]
pub enum LauncherUpdate {
    /// Startup reset (`progress-visible=false`, `progress=0.0`).
    Reset,
    /// Delay animation started (`progress-visible=true`).
    Started,
    /// Animation value changed (`progress=0.0..=1.0`).
    Progress(f64),
    /// Animation stopped/canceled (`progress-visible=false`).
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LauncherTick {
    pub updates: Vec<LauncherUpdate>,
    /// True when the delay reached its duration and the capture must run.
    pub finished: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LauncherProgress {
    running: bool,
    duration_ms: i64,
    elapsed_ms: i64,
    last_progress: f64,
}

impl Default for LauncherProgress {
    fn default() -> Self {
        Self {
            running: false,
            duration_ms: 0,
            elapsed_ms: 0,
            last_progress: 0.0,
        }
    }
}

impl LauncherProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_update() -> LauncherUpdate {
        LauncherUpdate::Reset
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn duration_ms(&self) -> i64 {
        self.duration_ms
    }

    pub fn elapsed_ms(&self) -> i64 {
        self.elapsed_ms
    }

    pub fn progress(&self) -> f64 {
        if self.running {
            self.last_progress
        } else {
            0.0
        }
    }

    pub fn remaining_ms(&self) -> i64 {
        if self.running {
            (self.duration_ms - self.elapsed_ms).max(0)
        } else {
            0
        }
    }

    /// `takeNewScreenshot` with `timeout > 0`: starts the animation and emits
    /// `Started` + initial `Progress(0.0)`. `delay_ms <= 0` does not start an
    /// animation (matching `noDelay` in the C++ source) and cancels any prior.
    pub fn start(&mut self, delay_ms: i64) -> Vec<LauncherUpdate> {
        if delay_ms <= 0 {
            let mut updates = Vec::new();
            if self.running {
                self.running = false;
                self.elapsed_ms = 0;
                self.last_progress = 0.0;
                updates.push(LauncherUpdate::Stopped);
            }
            return updates;
        }
        self.running = true;
        self.duration_ms = delay_ms;
        self.elapsed_ms = 0;
        self.last_progress = 0.0;
        vec![LauncherUpdate::Started, LauncherUpdate::Progress(0.0)]
    }

    /// Advances the animation to `elapsed_ms` since start. Emits a `Progress`
    /// update only when the value changes and `Stopped` when the duration is
    /// reached (`finished = true`).
    pub fn advance(&mut self, elapsed_ms: i64) -> LauncherTick {
        if !self.running {
            return LauncherTick::default();
        }
        let elapsed = elapsed_ms.clamp(0, self.duration_ms);
        self.elapsed_ms = elapsed;
        let progress = if self.duration_ms > 0 {
            (elapsed as f64 / self.duration_ms as f64).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut tick = LauncherTick::default();
        if (progress - self.last_progress).abs() > f64::EPSILON {
            self.last_progress = progress;
            tick.updates.push(LauncherUpdate::Progress(progress));
        }
        if elapsed >= self.duration_ms {
            self.running = false;
            self.elapsed_ms = 0;
            self.last_progress = 0.0;
            tick.updates.push(LauncherUpdate::Stopped);
            tick.finished = true;
        }
        tick
    }

    /// `m_delayAnimation->stop()` on cancel/replacement.
    pub fn cancel(&mut self) -> Option<LauncherUpdate> {
        if self.running {
            self.running = false;
            self.elapsed_ms = 0;
            self.last_progress = 0.0;
            Some(LauncherUpdate::Stopped)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_delay_does_not_show_progress() {
        let mut launcher = LauncherProgress::new();
        assert!(launcher.start(0).is_empty());
        assert!(!launcher.is_running());
        assert_eq!(launcher.advance(100), LauncherTick::default());
    }

    #[test]
    fn start_advance_finish_matches_animation() {
        let mut launcher = LauncherProgress::new();
        assert_eq!(
            launcher.start(1000),
            vec![LauncherUpdate::Started, LauncherUpdate::Progress(0.0)]
        );
        assert!(launcher.is_running());
        assert_eq!(launcher.remaining_ms(), 1000);

        let tick = launcher.advance(250);
        assert_eq!(tick.updates, vec![LauncherUpdate::Progress(0.25)]);
        assert!(!tick.finished);
        assert_eq!(launcher.progress(), 0.25);
        assert_eq!(launcher.remaining_ms(), 750);

        // Same elapsed emits no duplicate progress update.
        assert!(launcher.advance(250).updates.is_empty());

        let done = launcher.advance(1000);
        assert_eq!(
            done.updates,
            vec![LauncherUpdate::Progress(1.0), LauncherUpdate::Stopped]
        );
        assert!(done.finished);
        assert!(!launcher.is_running());
        assert_eq!(launcher.progress(), 0.0);
        assert_eq!(launcher.remaining_ms(), 0);
    }

    #[test]
    fn cancel_and_restart_emit_stopped_and_reset_progress() {
        let mut launcher = LauncherProgress::new();
        let _ = launcher.start(500);
        let _ = launcher.advance(100);
        assert_eq!(launcher.cancel(), Some(LauncherUpdate::Stopped));
        assert_eq!(launcher.cancel(), None);

        let _ = launcher.start(400);
        let _ = launcher.advance(200);
        // Restart replaces the previous animation.
        let updates = launcher.start(300);
        assert_eq!(
            updates,
            vec![LauncherUpdate::Started, LauncherUpdate::Progress(0.0)]
        );
        assert_eq!(launcher.progress(), 0.0);
        assert_eq!(launcher.duration_ms(), 300);
    }

    #[test]
    fn reset_update_variant_exists() {
        assert_eq!(LauncherProgress::reset_update(), LauncherUpdate::Reset);
    }
}
