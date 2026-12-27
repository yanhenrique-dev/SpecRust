//! Mode/delay orchestration ported from SpectacleCore::toGrabMode and the
//! QVariantAnimation delay logic in SpectacleCore.cpp.

use spectacle_domain::{CaptureMode, GrabMode};

/// Bitmask equivalent of ImagePlatform::GrabModes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GrabModeSet(u8);

impl GrabModeSet {
    pub const NONE: Self = Self(0);
    pub const ALL_SCREENS: Self = Self(0b0000001);
    pub const CURRENT_SCREEN: Self = Self(0b0000010);
    pub const ACTIVE_WINDOW: Self = Self(0b0000100);
    pub const WINDOW_UNDER_CURSOR: Self = Self(0b0001000);
    pub const TRANSIENT_WITH_PARENT: Self = Self(0b0010000);
    pub const ALL_SCREENS_SCALED: Self = Self(0b0100000);
    pub const PER_SCREEN_IMAGE_NATIVE: Self = Self(0b1000000);

    pub const fn from_bit(mode: GrabMode) -> Self {
        Self(match mode {
            GrabMode::AllScreens => Self::ALL_SCREENS.0,
            GrabMode::CurrentScreen => Self::CURRENT_SCREEN.0,
            GrabMode::ActiveWindow => Self::ACTIVE_WINDOW.0,
            GrabMode::WindowUnderCursor => Self::WINDOW_UNDER_CURSOR.0,
            GrabMode::TransientWithParent => Self::TRANSIENT_WITH_PARENT.0,
            GrabMode::AllScreensScaled => Self::ALL_SCREENS_SCALED.0,
            GrabMode::PerScreenImageNative => Self::PER_SCREEN_IMAGE_NATIVE.0,
        })
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Mirror of ImagePlatformKWin::updateSupportedGrabModes (before available
    /// screens are known; callers add CurrentScreen/AllScreensScaled for >1).
    pub const fn kwin_single_screen() -> Self {
        Self::ALL_SCREENS
            .union(Self::WINDOW_UNDER_CURSOR)
            .union(Self::PER_SCREEN_IMAGE_NATIVE)
            .union(Self::ACTIVE_WINDOW)
    }

    /// Mirror of ImagePlatformKWin::updateSupportedGrabModes.
    pub const fn kwin(screen_count: usize) -> Self {
        let mut modes = Self::kwin_single_screen();
        if screen_count > 1 {
            modes = modes
                .union(Self::CURRENT_SCREEN)
                .union(Self::ALL_SCREENS_SCALED);
        }
        modes
    }

    /// ImagePlatformNull::supportedGrabModes (CAP-02/26).
    pub const fn null() -> Self {
        Self::ALL_SCREENS
            .union(Self::CURRENT_SCREEN)
            .union(Self::ACTIVE_WINDOW)
            .union(Self::WINDOW_UNDER_CURSOR)
            .union(Self::TRANSIENT_WITH_PARENT)
            .union(Self::ALL_SCREENS_SCALED)
    }

    /// Mirror of ImagePlatformXcb::updateSupportedGrabModes.
    pub const fn xcb(screen_count: usize) -> Self {
        let mut modes = Self::ALL_SCREENS
            .union(Self::ACTIVE_WINDOW)
            .union(Self::WINDOW_UNDER_CURSOR)
            .union(Self::TRANSIENT_WITH_PARENT)
            .union(Self::PER_SCREEN_IMAGE_NATIVE);
        if screen_count > 1 {
            modes = modes.union(Self::CURRENT_SCREEN);
        }
        modes
    }
}

/// Bitmask equivalent of ImagePlatform::ShutterModes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShutterModes(u8);

impl ShutterModes {
    pub const NONE: Self = Self(0);
    pub const IMMEDIATE: Self = Self(0x01);
    pub const ON_CLICK: Self = Self(0x02);
    pub const BOTH: Self = Self(0x01 | 0x02);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
    /// ImagePlatformXcb::supportedShutterModes.
    pub const fn xcb() -> Self {
        Self::BOTH
    }
    /// ImagePlatformNull::supportedShutterModes.
    pub const fn null() -> Self {
        Self::BOTH
    }
    /// ImagePlatformKWin::supportedShutterModes (only Immediate).
    pub const fn kwin() -> Self {
        Self::IMMEDIATE
    }
}

/// Port of SpectacleCore::toGrabMode. Returns the effective grab mode, or None
/// when the backend supports no usable mode.
pub fn resolve_grab_mode(capture_mode: CaptureMode, supported: GrabModeSet) -> Option<GrabMode> {
    if capture_mode == CaptureMode::CurrentScreen && supported.contains(GrabModeSet::CURRENT_SCREEN)
    {
        Some(GrabMode::CurrentScreen)
    } else if capture_mode == CaptureMode::ActiveWindow
        && supported.contains(GrabModeSet::ACTIVE_WINDOW)
    {
        Some(GrabMode::ActiveWindow)
    } else if capture_mode == CaptureMode::WindowUnderCursor
        && supported.contains(GrabModeSet::WINDOW_UNDER_CURSOR)
    {
        if supported.contains(GrabModeSet::TRANSIENT_WITH_PARENT) {
            Some(GrabMode::TransientWithParent)
        } else {
            Some(GrabMode::WindowUnderCursor)
        }
    } else if capture_mode == CaptureMode::RectangularRegion
        && supported.contains(GrabModeSet::PER_SCREEN_IMAGE_NATIVE)
    {
        Some(GrabMode::PerScreenImageNative)
    } else if capture_mode == CaptureMode::AllScreensScaled
        && supported.contains(GrabModeSet::ALL_SCREENS_SCALED)
    {
        Some(GrabMode::AllScreensScaled)
    } else if supported.contains(GrabModeSet::ALL_SCREENS) {
        Some(GrabMode::AllScreens)
    } else {
        None
    }
}

/// Reverse mapping used for notification titles (SpectacleCore::toCaptureMode
/// with CurrentScreen supported); `has_current_screen` mirrors the KWin/XCB
/// backend capability that distinguishes AllScreens from FullScreen.
pub fn capture_mode_for_grab(grab: GrabMode, has_current_screen: bool) -> CaptureMode {
    match grab {
        GrabMode::CurrentScreen => CaptureMode::CurrentScreen,
        GrabMode::ActiveWindow => CaptureMode::ActiveWindow,
        GrabMode::WindowUnderCursor | GrabMode::TransientWithParent => {
            CaptureMode::WindowUnderCursor
        }
        GrabMode::PerScreenImageNative => CaptureMode::RectangularRegion,
        GrabMode::AllScreensScaled => CaptureMode::AllScreensScaled,
        GrabMode::AllScreens => {
            if has_current_screen {
                CaptureMode::AllScreens
            } else {
                CaptureMode::FullScreen
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutterPlan {
    /// Capture immediately after `delay_ms` (>= 0).
    Immediate { delay_ms: u64 },
    /// Wait for a click (timeout negative/invalidated).
    OnClick,
}

/// Port of the beginning of SpectacleCore::takeNewScreenshot(grabMode, timeout, ...):
/// a negative timeout requests OnClick; if OnClick is unsupported (KWin) or
/// Immediate is unsupported, it falls back to OnClick when available, otherwise
/// clamps delay to >= 0.
pub fn plan_shutter(
    timeout_ms: i64,
    immediate_supported: bool,
    on_click_supported: bool,
) -> ShutterPlan {
    if (timeout_ms < 0 || !immediate_supported) && on_click_supported {
        ShutterPlan::OnClick
    } else {
        ShutterPlan::Immediate {
            delay_ms: timeout_ms.max(0) as u64,
        }
    }
}

/// Effective delay for takeNewScreenshot(int captureMode, timeout, ...):
/// when on-click was requested but unsupported, the saved captureDelay (in ms)
/// is used instead (SpectacleCore.cpp).
pub fn resolve_capture_timeout(
    requested_timeout_ms: i64,
    capture_delay_ms: i64,
    on_click_supported: bool,
) -> i64 {
    if requested_timeout_ms < 0 && !on_click_supported {
        capture_delay_ms.max(0)
    } else {
        requested_timeout_ms
    }
}

/// CAP-31: atrasos mínimos de 50 ms no XCB e 200 ms em Plasma antigo com
/// compositing ativo (SpectacleCore::takeNewScreenshot).
pub fn effective_capture_delay_ms(
    requested_timeout_ms: i64,
    is_xcb: bool,
    old_plasma_compositing: bool,
) -> i64 {
    let timeout = requested_timeout_ms.max(0);
    if old_plasma_compositing {
        timeout.max(200)
    } else if is_xcb {
        timeout.max(50)
    } else {
        timeout
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayTick {
    pub remaining_ms: u64,
    pub progress: f64,
    /// Spectacle hides all windows when <= 500 ms remain during the countdown.
    pub hide_windows: bool,
    pub finished: bool,
}

/// Pure model of the QVariantAnimation delay/countdown in SpectacleCore.cpp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayState {
    total_ms: u64,
    elapsed_ms: u64,
    running: bool,
}

impl DelayState {
    pub fn new(total_ms: u64) -> Self {
        Self {
            total_ms,
            elapsed_ms: 0,
            running: total_ms > 0,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn total_ms(&self) -> u64 {
        self.total_ms
    }

    /// Advance by `delta_ms`. Returns the new tick state. When total_ms == 0 the
    /// state is already finished (C++ uses an immediate singleShot instead).
    pub fn tick(&mut self, delta_ms: u64) -> DelayTick {
        if !self.running {
            return DelayTick {
                remaining_ms: 0,
                progress: 0.0,
                hide_windows: false,
                finished: true,
            };
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms).min(self.total_ms);
        let remaining = self.total_ms - self.elapsed_ms;
        let finished = remaining == 0;
        let progress = self.elapsed_ms as f64 / self.total_ms as f64;
        let hide_windows = remaining <= 500;
        if finished {
            self.running = false;
        }
        DelayTick {
            remaining_ms: remaining,
            progress,
            hide_windows,
            finished,
        }
    }

    /// Stop countdown; remaining becomes 0 and progress resets (C++ stops the
    /// QVariantAnimation and sets currentTime(0)).
    pub fn cancel(&mut self) -> DelayTick {
        self.running = false;
        self.elapsed_ms = 0;
        DelayTick {
            remaining_ms: 0,
            progress: 0.0,
            hide_windows: false,
            finished: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kwin_and_xcb_supported_modes_match_cpp() {
        let k1 = GrabModeSet::kwin(1);
        assert_eq!(
            k1,
            GrabModeSet::ALL_SCREENS
                .union(GrabModeSet::WINDOW_UNDER_CURSOR)
                .union(GrabModeSet::PER_SCREEN_IMAGE_NATIVE)
                .union(GrabModeSet::ACTIVE_WINDOW)
        );
        assert!(!k1.contains(GrabModeSet::CURRENT_SCREEN));
        let k2 = GrabModeSet::kwin(2);
        assert!(k2.contains(GrabModeSet::CURRENT_SCREEN));
        assert!(k2.contains(GrabModeSet::ALL_SCREENS_SCALED));

        let x1 = GrabModeSet::xcb(1);
        assert!(x1.contains(GrabModeSet::ALL_SCREENS));
        assert!(x1.contains(GrabModeSet::ACTIVE_WINDOW));
        assert!(x1.contains(GrabModeSet::WINDOW_UNDER_CURSOR));
        assert!(x1.contains(GrabModeSet::TRANSIENT_WITH_PARENT));
        assert!(x1.contains(GrabModeSet::PER_SCREEN_IMAGE_NATIVE));
        assert!(!x1.contains(GrabModeSet::CURRENT_SCREEN));
        assert!(!x1.contains(GrabModeSet::ALL_SCREENS_SCALED));
        let x2 = GrabModeSet::xcb(2);
        assert!(x2.contains(GrabModeSet::CURRENT_SCREEN));
        assert!(!x2.contains(GrabModeSet::ALL_SCREENS_SCALED));

        assert_eq!(ShutterModes::xcb(), ShutterModes::BOTH);
        assert_eq!(ShutterModes::kwin(), ShutterModes::IMMEDIATE);
        assert_eq!(ShutterModes::xcb().bits(), 3);
    }

    #[test]
    fn resolve_grab_mode_follows_spectacle_core_fallbacks() {
        // Full supported set: each mode maps directly.
        let all = GrabModeSet::NONE
            .union(GrabModeSet::ALL_SCREENS)
            .union(GrabModeSet::CURRENT_SCREEN)
            .union(GrabModeSet::ACTIVE_WINDOW)
            .union(GrabModeSet::WINDOW_UNDER_CURSOR)
            .union(GrabModeSet::TRANSIENT_WITH_PARENT)
            .union(GrabModeSet::ALL_SCREENS_SCALED)
            .union(GrabModeSet::PER_SCREEN_IMAGE_NATIVE);
        assert_eq!(
            resolve_grab_mode(CaptureMode::RectangularRegion, all),
            Some(GrabMode::PerScreenImageNative)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::AllScreens, all),
            Some(GrabMode::AllScreens)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::AllScreensScaled, all),
            Some(GrabMode::AllScreensScaled)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::CurrentScreen, all),
            Some(GrabMode::CurrentScreen)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::ActiveWindow, all),
            Some(GrabMode::ActiveWindow)
        );
        // WindowUnderCursor prefers TransientWithParent when supported.
        assert_eq!(
            resolve_grab_mode(CaptureMode::WindowUnderCursor, all),
            Some(GrabMode::TransientWithParent)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::FullScreen, all),
            Some(GrabMode::AllScreens)
        );

        // XCB multi-screen: no AllScreensScaled => falls back to AllScreens; WindowUnderCursor => TransientWithParent.
        let xcb2 = GrabModeSet::xcb(2);
        assert_eq!(
            resolve_grab_mode(CaptureMode::AllScreensScaled, xcb2),
            Some(GrabMode::AllScreens)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::WindowUnderCursor, xcb2),
            Some(GrabMode::TransientWithParent)
        );
        // XCB single screen: CurrentScreen unsupported => falls back to AllScreens.
        let xcb1 = GrabModeSet::xcb(1);
        assert_eq!(
            resolve_grab_mode(CaptureMode::CurrentScreen, xcb1),
            Some(GrabMode::AllScreens)
        );
        // KWin single screen: CurrentScreen/AllScreensScaled fall back to AllScreens; WindowUnderCursor stays WindowUnderCursor.
        let kwin1 = GrabModeSet::kwin(1);
        assert_eq!(
            resolve_grab_mode(CaptureMode::CurrentScreen, kwin1),
            Some(GrabMode::AllScreens)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::AllScreensScaled, kwin1),
            Some(GrabMode::AllScreens)
        );
        assert_eq!(
            resolve_grab_mode(CaptureMode::WindowUnderCursor, kwin1),
            Some(GrabMode::WindowUnderCursor)
        );
        // No modes at all => None.
        assert_eq!(
            resolve_grab_mode(CaptureMode::FullScreen, GrabModeSet::NONE),
            None
        );
    }

    #[test]
    fn capture_mode_for_grab_matches_titles() {
        assert_eq!(
            capture_mode_for_grab(GrabMode::AllScreens, true),
            CaptureMode::AllScreens
        );
        assert_eq!(
            capture_mode_for_grab(GrabMode::AllScreens, false),
            CaptureMode::FullScreen
        );
        assert_eq!(
            capture_mode_for_grab(GrabMode::TransientWithParent, true),
            CaptureMode::WindowUnderCursor
        );
        assert_eq!(
            capture_mode_for_grab(GrabMode::PerScreenImageNative, false),
            CaptureMode::RectangularRegion
        );
        assert_eq!(
            capture_mode_for_grab(GrabMode::ActiveWindow, false),
            CaptureMode::ActiveWindow
        );
        assert_eq!(
            capture_mode_for_grab(GrabMode::CurrentScreen, false),
            CaptureMode::CurrentScreen
        );
        assert_eq!(
            capture_mode_for_grab(GrabMode::AllScreensScaled, false),
            CaptureMode::AllScreensScaled
        );
    }

    #[test]
    fn shutter_plan_and_timeout_resolution() {
        // Immediate with positive delay.
        assert_eq!(
            plan_shutter(1500, true, true),
            ShutterPlan::Immediate { delay_ms: 1500 }
        );
        // Negative timeout -> OnClick when supported.
        assert_eq!(plan_shutter(-1, true, true), ShutterPlan::OnClick);
        // Negative timeout but no OnClick (KWin) -> Immediate 0.
        assert_eq!(
            plan_shutter(-1, true, false),
            ShutterPlan::Immediate { delay_ms: 0 }
        );
        // No Immediate support but OnClick available -> OnClick even with timeout 0.
        assert_eq!(plan_shutter(0, false, true), ShutterPlan::OnClick);
        // Neither supported -> clamped immediate.
        assert_eq!(
            plan_shutter(-100, false, false),
            ShutterPlan::Immediate { delay_ms: 0 }
        );
        assert_eq!(
            plan_shutter(250, true, false),
            ShutterPlan::Immediate { delay_ms: 250 }
        );

        // Settings.captureOnClick (-1) on KWin falls back to captureDelay.
        assert_eq!(resolve_capture_timeout(-1, 2500, false), 2500);
        assert_eq!(resolve_capture_timeout(-1, 2500, true), -1);
        assert_eq!(resolve_capture_timeout(750, 2500, false), 750);
        assert_eq!(resolve_capture_timeout(-1, -50, false), 0);
    }

    #[test]
    fn null_platform_modes_match_upstream() {
        assert_eq!(GrabModeSet::null().bits(), 63);
        assert_eq!(ShutterModes::null().bits(), 3);
        assert_eq!(GrabModeSet::xcb(1).bits(), 93);
        assert_eq!(GrabModeSet::xcb(2).bits(), 95);
        assert_eq!(GrabModeSet::kwin(1).bits(), 77);
        assert_eq!(GrabModeSet::kwin(2).bits(), 111);
        assert_eq!(ShutterModes::kwin().bits(), 1);
        assert_eq!(ShutterModes::xcb().bits(), 3);
    }

    #[test]
    fn minimum_capture_delays_match_cpp() {
        assert_eq!(effective_capture_delay_ms(0, false, false), 0);
        assert_eq!(effective_capture_delay_ms(0, true, false), 50);
        assert_eq!(effective_capture_delay_ms(20, true, false), 50);
        assert_eq!(effective_capture_delay_ms(1500, true, false), 1500);
        assert_eq!(effective_capture_delay_ms(-1, true, false), 50);
        assert_eq!(effective_capture_delay_ms(0, true, true), 200);
        assert_eq!(effective_capture_delay_ms(100, false, true), 200);
        assert_eq!(effective_capture_delay_ms(500, false, true), 500);
    }

    #[test]
    fn delay_state_ticks_hide_cancel_and_finish() {
        let mut delay = DelayState::new(3000);
        assert!(delay.is_running());
        assert_eq!(delay.total_ms(), 3000);
        let t = delay.tick(1000);
        assert_eq!(t.remaining_ms, 2000);
        assert!((t.progress - 1.0 / 3.0).abs() < 1e-9);
        assert!(!t.hide_windows);
        assert!(!t.finished);

        let t = delay.tick(1500); // remaining 500 => hides windows
        assert_eq!(t.remaining_ms, 500);
        assert!(t.hide_windows);
        assert!(!t.finished);

        let t = delay.tick(500);
        assert_eq!(t.remaining_ms, 0);
        assert!(t.finished);
        assert!(t.hide_windows);
        assert!((t.progress - 1.0).abs() < 1e-9);
        assert!(!delay.is_running());

        // Tick after finish stays finished.
        let t2 = delay.tick(500);
        assert!(t2.finished);
        assert_eq!(t2.remaining_ms, 0);
        assert!(!t2.hide_windows);

        // Cancel resets state and reports 0 remaining/progress.
        let mut delay2 = DelayState::new(5000);
        let _ = delay2.tick(400);
        let c = delay2.cancel();
        assert!(c.finished);
        assert_eq!(c.remaining_ms, 0);
        assert_eq!(c.progress, 0.0);
        assert!(!c.hide_windows);
        assert!(!delay2.is_running());

        // Zero duration is not running and tick is already finished.
        let mut zero = DelayState::new(0);
        assert!(!zero.is_running());
        assert!(zero.tick(10).finished);
    }

    #[test]
    fn delay_state_clamps_overshoot_and_is_monotonic() {
        let mut d = DelayState::new(1200);
        let a = d.tick(600);
        let b = d.tick(10_000);
        assert!(a.progress <= b.progress);
        assert!(b.finished);
        assert_eq!(b.remaining_ms, 0);
        let _ = d.tick(1);
        assert_eq!(d.tick(1).progress, 0.0);
    }
}
