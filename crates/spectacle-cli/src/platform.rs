//! Platform override environment variables (PlatformLoader.cpp port).
//!
//! `SPECTACLE_IMAGE_PLATFORM` accepts `ImagePlatformKWin`,
//! `ImagePlatformXcb` or `ImagePlatformNull`; `SPECTACLE_VIDEO_PLATFORM`
//! accepts `VideoPlatformWayland` or `VideoPlatformNull`. Invalid values
//! produce the upstream warning and fall back to automatic selection.

/// Image capture platform selected by PlatformLoader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagePlatform {
    KWin,
    Xcb,
    Null,
}

impl ImagePlatform {
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::KWin => "ImagePlatformKWin",
            Self::Xcb => "ImagePlatformXcb",
            Self::Null => "ImagePlatformNull",
        }
    }

    pub fn from_class_name(name: &str) -> Option<Self> {
        match name {
            "ImagePlatformKWin" => Some(Self::KWin),
            "ImagePlatformXcb" => Some(Self::Xcb),
            "ImagePlatformNull" => Some(Self::Null),
            _ => None,
        }
    }
}

/// Video recording platform selected by PlatformLoader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoPlatform {
    Wayland,
    Null,
}

impl VideoPlatform {
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::Wayland => "VideoPlatformWayland",
            Self::Null => "VideoPlatformNull",
        }
    }

    pub fn from_class_name(name: &str) -> Option<Self> {
        match name {
            "VideoPlatformWayland" => Some(Self::Wayland),
            "VideoPlatformNull" => Some(Self::Null),
            _ => None,
        }
    }
}

/// Result of platform selection: chosen platform + optional invalid-env warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformChoice<T> {
    pub platform: T,
    pub warning: Option<String>,
}

/// Result of video platform selection, including the X11 message carried by
/// `VideoPlatformNull` in the upstream implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPlatformChoice {
    pub platform: VideoPlatform,
    pub warning: Option<String>,
    pub message: Option<String>,
}

/// `getForcedImagePlatform` + `loadImagePlatform` (without Qt/KWin probes).
///
/// - `env_name`: value of `SPECTACLE_IMAGE_PLATFORM` (None/empty = automatic).
/// - `kwin_available`: `ImagePlatformKWin::isAvailable()`.
/// - `is_x11`: platform is X11.
/// - `xdg_session_type`: `XDG_SESSION_TYPE` (XCB is skipped on `wayland`).
pub fn select_image_platform(
    env_name: Option<&str>,
    kwin_available: bool,
    is_x11: bool,
    xdg_session_type: &str,
) -> PlatformChoice<ImagePlatform> {
    if let Some(name) = env_name.filter(|name| !name.is_empty()) {
        if let Some(platform) = ImagePlatform::from_class_name(name) {
            return PlatformChoice {
                platform,
                warning: None,
            };
        }
        let warning = format!("SPECTACLE_IMAGE_PLATFORM: {name} is invalid");
        // Upstream logs the warning and falls back to automatic selection.
        let platform = auto_image_platform(kwin_available, is_x11, xdg_session_type);
        return PlatformChoice {
            platform,
            warning: Some(warning),
        };
    }
    PlatformChoice {
        platform: auto_image_platform(kwin_available, is_x11, xdg_session_type),
        warning: None,
    }
}

fn auto_image_platform(
    kwin_available: bool,
    is_x11: bool,
    xdg_session_type: &str,
) -> ImagePlatform {
    let is_really_x11 = is_x11 && xdg_session_type != "wayland";
    if kwin_available {
        ImagePlatform::KWin
    } else if is_really_x11 {
        ImagePlatform::Xcb
    } else {
        ImagePlatform::Null
    }
}

/// `getForcedVideoPlatform` + `loadVideoPlatform`.
pub fn select_video_platform(
    env_name: Option<&str>,
    is_wayland: bool,
    is_x11: bool,
) -> VideoPlatformChoice {
    if let Some(name) = env_name.filter(|name| !name.is_empty()) {
        if let Some(platform) = VideoPlatform::from_class_name(name) {
            return VideoPlatformChoice {
                platform,
                warning: None,
                message: None,
            };
        }
        let warning = format!("SPECTACLE_VIDEO_PLATFORM: {name} is invalid");
        let auto = auto_video_platform(is_wayland, is_x11);
        return VideoPlatformChoice {
            platform: auto.platform,
            warning: Some(warning),
            message: auto.message,
        };
    }
    auto_video_platform(is_wayland, is_x11)
}

fn auto_video_platform(is_wayland: bool, is_x11: bool) -> VideoPlatformChoice {
    if is_wayland {
        VideoPlatformChoice {
            platform: VideoPlatform::Wayland,
            warning: None,
            message: None,
        }
    } else if is_x11 {
        VideoPlatformChoice {
            platform: VideoPlatform::Null,
            warning: None,
            message: Some("Screen recording is not available on X11.".to_string()),
        }
    } else {
        VideoPlatformChoice {
            platform: VideoPlatform::Null,
            warning: None,
            message: None,
        }
    }
}

pub const WAYLAND_KWIN_REQUIRED_MESSAGE: &str = "On Wayland, Spectacle requires KDE Plasma's KWin compositor, which does not seem to be available. Use Spectacle on KDE Plasma, or use a different screenshot tool.";

/// Result of the `Main.cpp` Wayland/KWin guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandKwinGuard {
    pub message: Option<&'static str>,
    /// `Some(1)` for `--background`/`--dbus` (returns early); `None` for GUI
    /// (shows an error dialog and continues).
    pub exit_code: Option<i32>,
    pub error_dialog: bool,
}

/// Port of the `KWindowSystem::isPlatformWayland() && !ImagePlatformKWin::isAvailable()`
/// check in `Main.cpp`.
pub fn wayland_kwin_guard(
    is_wayland: bool,
    kwin_available: bool,
    background_or_dbus: bool,
) -> WaylandKwinGuard {
    if is_wayland && !kwin_available {
        if background_or_dbus {
            WaylandKwinGuard {
                message: Some(WAYLAND_KWIN_REQUIRED_MESSAGE),
                exit_code: Some(1),
                error_dialog: false,
            }
        } else {
            WaylandKwinGuard {
                message: Some(WAYLAND_KWIN_REQUIRED_MESSAGE),
                exit_code: None,
                error_dialog: true,
            }
        }
    } else {
        WaylandKwinGuard {
            message: None,
            exit_code: None,
            error_dialog: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_without_kwin_guard_matches_main_cpp() {
        let blocked_bg = wayland_kwin_guard(true, false, true);
        assert_eq!(blocked_bg.message, Some(WAYLAND_KWIN_REQUIRED_MESSAGE));
        assert_eq!(blocked_bg.exit_code, Some(1));
        assert!(!blocked_bg.error_dialog);

        let blocked_gui = wayland_kwin_guard(true, false, false);
        assert_eq!(blocked_gui.message, Some(WAYLAND_KWIN_REQUIRED_MESSAGE));
        assert_eq!(blocked_gui.exit_code, None);
        assert!(blocked_gui.error_dialog);

        for (wayland, kwin) in [(true, true), (false, false), (false, true)] {
            let ok = wayland_kwin_guard(wayland, kwin, false);
            assert_eq!(ok.message, None);
            assert_eq!(ok.exit_code, None);
            assert!(!ok.error_dialog);
        }
    }

    #[test]
    fn image_env_forces_known_platforms() {
        for (name, expected) in [
            ("ImagePlatformKWin", ImagePlatform::KWin),
            ("ImagePlatformXcb", ImagePlatform::Xcb),
            ("ImagePlatformNull", ImagePlatform::Null),
        ] {
            let choice = select_image_platform(Some(name), false, false, "");
            assert_eq!(choice.platform, expected);
            assert!(choice.warning.is_none());
        }
    }

    #[test]
    fn image_env_invalid_warns_and_falls_back_to_auto() {
        let choice = select_image_platform(Some("Bogus"), true, false, "wayland");
        assert_eq!(choice.platform, ImagePlatform::KWin);
        assert_eq!(
            choice.warning.as_deref(),
            Some("SPECTACLE_IMAGE_PLATFORM: Bogus is invalid")
        );
        let choice = select_image_platform(Some("Bogus"), false, true, "x11");
        assert_eq!(choice.platform, ImagePlatform::Xcb);
    }

    #[test]
    fn image_auto_prefers_kwin_then_x11_unless_wayland_session() {
        assert_eq!(
            select_image_platform(None, true, true, "x11").platform,
            ImagePlatform::KWin
        );
        assert_eq!(
            select_image_platform(None, false, true, "x11").platform,
            ImagePlatform::Xcb
        );
        assert_eq!(
            select_image_platform(None, false, true, "wayland").platform,
            ImagePlatform::Null
        );
        assert_eq!(
            select_image_platform(Some(""), false, false, "").platform,
            ImagePlatform::Null
        );
    }

    #[test]
    fn video_env_forces_known_platforms() {
        let choice = select_video_platform(Some("VideoPlatformWayland"), false, true);
        assert_eq!(choice.platform, VideoPlatform::Wayland);
        assert!(choice.warning.is_none() && choice.message.is_none());
        let choice = select_video_platform(Some("VideoPlatformNull"), true, false);
        assert_eq!(choice.platform, VideoPlatform::Null);
        assert!(choice.warning.is_none() && choice.message.is_none());
    }

    #[test]
    fn video_env_invalid_warns_and_falls_back() {
        let choice = select_video_platform(Some("Nope"), true, false);
        assert_eq!(choice.platform, VideoPlatform::Wayland);
        assert_eq!(
            choice.warning.as_deref(),
            Some("SPECTACLE_VIDEO_PLATFORM: Nope is invalid")
        );
        let choice = select_video_platform(Some("Nope"), false, true);
        assert_eq!(choice.platform, VideoPlatform::Null);
        assert_eq!(
            choice.message.as_deref(),
            Some("Screen recording is not available on X11.")
        );
    }

    #[test]
    fn video_auto_wayland_x11_and_headless() {
        assert_eq!(
            select_video_platform(None, true, false).platform,
            VideoPlatform::Wayland
        );
        let x11 = select_video_platform(None, false, true);
        assert_eq!(x11.platform, VideoPlatform::Null);
        assert_eq!(
            x11.message.as_deref(),
            Some("Screen recording is not available on X11.")
        );
        let null = select_video_platform(None, false, false);
        assert_eq!(null.platform, VideoPlatform::Null);
        assert!(null.message.is_none());
    }

    #[test]
    fn class_names_roundtrip() {
        for platform in [ImagePlatform::KWin, ImagePlatform::Xcb, ImagePlatform::Null] {
            assert_eq!(
                ImagePlatform::from_class_name(platform.class_name()),
                Some(platform)
            );
        }
        for platform in [VideoPlatform::Wayland, VideoPlatform::Null] {
            assert_eq!(
                VideoPlatform::from_class_name(platform.class_name()),
                Some(platform)
            );
        }
    }
}
