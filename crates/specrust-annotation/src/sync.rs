//! Debounced annotation → export-image synchronization state machine
//! ported from `SpectacleCore.cpp` (`m_annotationSyncTimer`, 400 ms
//! single-shot, `syncExportImage()` and `setExportImage()`).

/// Debounce interval before rendering annotations to the export image.
pub const ANNOTATION_SYNC_DEBOUNCE_MS: u64 = 400;

/// Action the shell must take after a state transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncAction {
    None,
    /// `repaintNeeded`: (re)start the 400 ms single-shot timer.
    StartDebounceTimer,
    /// Timer fired or `syncExportImage()` forced a render: render now,
    /// attach `canvasRect.topLeft()` as logicalXY and pass to ExportManager.
    RenderImage,
}

/// Pure debounce state; the Qt shell owns the actual `QTimer` and
/// `AnnotationDocument`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnnotationSyncState {
    debounce_active: bool,
    pending_render: bool,
}

impl AnnotationSyncState {
    pub fn new() -> Self {
        Self::default()
    }

    /// True while the 400 ms single-shot timer is active.
    pub fn is_debounce_active(&self) -> bool {
        self.debounce_active
    }

    /// True when a repaint has been requested and not yet rendered.
    pub fn is_render_pending(&self) -> bool {
        self.pending_render
    }

    /// `AnnotationDocument::repaintNeeded` → `m_annotationSyncTimer->start()`.
    pub fn on_repaint_needed(&mut self) -> SyncAction {
        self.debounce_active = true;
        self.pending_render = true;
        SyncAction::StartDebounceTimer
    }

    /// `m_annotationSyncTimer` timeout: renders only if a repaint is pending.
    pub fn on_debounce_timeout(&mut self) -> SyncAction {
        if !self.debounce_active {
            return SyncAction::None;
        }
        self.debounce_active = false;
        if self.pending_render {
            self.pending_render = false;
            SyncAction::RenderImage
        } else {
            SyncAction::None
        }
    }

    /// `SpectacleCore::syncExportImage()`: when the timer is active, stop it
    /// and render immediately; otherwise no-op (the export image is current).
    pub fn force_sync(&mut self) -> SyncAction {
        if !self.debounce_active {
            return SyncAction::None;
        }
        self.debounce_active = false;
        self.pending_render = false;
        SyncAction::RenderImage
    }

    /// `SpectacleCore::setExportImage()`: stop the timer and mark current.
    pub fn on_export_image_set(&mut self) {
        self.debounce_active = false;
        self.pending_render = false;
    }

    /// New capture / new base image: annotations are cleared, timer stopped
    /// and export image replaced with the fresh screenshot.
    pub fn on_new_capture(&mut self) {
        self.on_export_image_set();
    }

    /// Accepting a crop region forces a sync after `cropCanvas`.
    pub fn on_canvas_cropped(&mut self) -> SyncAction {
        self.force_sync()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounce_interval_is_400ms() {
        assert_eq!(ANNOTATION_SYNC_DEBOUNCE_MS, 400);
    }

    #[test]
    fn repaint_starts_timer_and_timeout_renders_once() {
        let mut state = AnnotationSyncState::new();
        assert!(!state.is_debounce_active());
        assert!(!state.is_render_pending());
        assert_eq!(state.on_repaint_needed(), SyncAction::StartDebounceTimer);
        assert!(state.is_debounce_active());
        assert!(state.is_render_pending());
        assert_eq!(state.on_debounce_timeout(), SyncAction::RenderImage);
        assert!(!state.is_debounce_active());
        assert!(!state.is_render_pending());
        assert_eq!(state.on_debounce_timeout(), SyncAction::None);
    }

    #[test]
    fn repeated_repaints_restart_timer_and_render_once() {
        let mut state = AnnotationSyncState::new();
        state.on_repaint_needed();
        state.on_repaint_needed();
        assert_eq!(state.on_debounce_timeout(), SyncAction::RenderImage);
        assert_eq!(state.on_debounce_timeout(), SyncAction::None);
    }

    #[test]
    fn force_sync_renders_only_when_timer_active() {
        let mut state = AnnotationSyncState::new();
        assert_eq!(state.force_sync(), SyncAction::None);
        state.on_repaint_needed();
        assert_eq!(state.force_sync(), SyncAction::RenderImage);
        assert!(!state.is_debounce_active());
        assert!(!state.is_render_pending());
        assert_eq!(state.force_sync(), SyncAction::None);
        assert_eq!(state.on_debounce_timeout(), SyncAction::None);
    }

    #[test]
    fn set_export_image_stops_timer_without_render() {
        let mut state = AnnotationSyncState::new();
        state.on_repaint_needed();
        state.on_export_image_set();
        assert!(!state.is_debounce_active());
        assert!(!state.is_render_pending());
        assert_eq!(state.on_debounce_timeout(), SyncAction::None);
        assert_eq!(state.force_sync(), SyncAction::None);
    }

    #[test]
    fn new_capture_clears_pending_sync() {
        let mut state = AnnotationSyncState::new();
        state.on_repaint_needed();
        state.on_new_capture();
        assert!(!state.is_debounce_active());
        assert!(!state.is_render_pending());
        assert_eq!(state.force_sync(), SyncAction::None);
    }

    #[test]
    fn new_repaint_after_render_works_again() {
        let mut state = AnnotationSyncState::new();
        state.on_repaint_needed();
        assert_eq!(state.on_debounce_timeout(), SyncAction::RenderImage);
        state.on_repaint_needed();
        assert_eq!(state.force_sync(), SyncAction::RenderImage);
        state.on_repaint_needed();
        assert_eq!(state.on_debounce_timeout(), SyncAction::RenderImage);
    }

    #[test]
    fn canvas_crop_forces_sync_like_accept_region_flow() {
        let mut state = AnnotationSyncState::new();
        state.on_repaint_needed();
        assert_eq!(state.on_canvas_cropped(), SyncAction::RenderImage);
        assert!(!state.is_debounce_active());
    }
}
