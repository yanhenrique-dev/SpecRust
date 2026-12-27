//! F8.2: ponte do binário `spectacle` para janelas/core QML.
#![allow(unsafe_code)]

use cxx_qt_lib::{QByteArray, QString};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }
    unsafe extern "C++" {
        include!("spectacle-qt/cpp/core_factory.h");
        include!("spectacle-qt/cpp/screens_shim.h");
        #[cxx_name = "spectacle_qt_main_apply_platform_modes"]
        fn apply_platform_modes_raw(grab_modes: i32, shutter_modes: i32);
        #[cxx_name = "spectacle_qt_platform_is_wayland"]
        fn platform_is_wayland() -> bool;
        #[cxx_name = "spectacle_qt_screen_entries"]
        fn screen_entries_raw() -> QStringList;
        #[cxx_name = "spectacle_qt_device_pixel_ratio"]
        fn device_pixel_ratio_raw() -> f64;
        #[cxx_name = "spectacle_qt_main_set_no_notify"]
        fn set_no_notify_raw(no_notify: bool);
        #[cxx_name = "spectacle_qt_main_set_desktop_file"]
        fn set_desktop_file(desktop_file: &QString);
        #[cxx_name = "spectacle_qt_main_show_dialog"]
        fn show_dialog();
        #[cxx_name = "spectacle_qt_main_dialog_visible"]
        fn dialog_visible() -> bool;
        #[cxx_name = "spectacle_qt_main_window_count"]
        fn window_count() -> i32;
        #[cxx_name = "spectacle_qt_main_process_events"]
        fn process_events(max_ms: i32);
        #[cxx_name = "spectacle_qt_main_edit_existing"]
        fn edit_existing(path: &QString) -> bool;
        #[cxx_name = "spectacle_qt_main_start_recording"]
        fn start_recording(mode: i32, with_pointer: bool, output_url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_main_finish_recording"]
        fn finish_recording();
        #[cxx_name = "spectacle_qt_main_set_fake_recording"]
        fn set_fake_recording(enabled: bool);
        #[cxx_name = "spectacle_qt_main_set_capture_delay"]
        fn set_capture_delay(remaining_ms: i32, progress: f64);
        #[cxx_name = "spectacle_qt_main_capture_delay_begin"]
        fn capture_delay_begin() -> i32;
        #[cxx_name = "spectacle_qt_main_capture_delay_hide"]
        fn capture_delay_hide();
        #[cxx_name = "spectacle_qt_main_capture_delay_restore"]
        fn capture_delay_restore();
        #[cxx_name = "spectacle_qt_main_has_viewer_window"]
        fn has_viewer_window() -> bool;
        #[cxx_name = "spectacle_qt_main_shutdown"]
        fn shutdown_raw();
        #[cxx_name = "spectacle_qt_main_cancel_screenshot"]
        fn cancel_screenshot();
        #[cxx_name = "spectacle_qt_main_keepalive_active"]
        fn keepalive_active_raw() -> bool;
        #[cxx_name = "spectacle_qt_main_capture_activation_token"]
        fn capture_activation_token_raw() -> bool;
        #[cxx_name = "spectacle_qt_main_show_error_message"]
        fn show_error_message_raw(message: &QString, start_mode: i32);
        #[cxx_name = "spectacle_qt_main_show_region_overlay"]
        #[allow(clippy::too_many_arguments)]
        fn show_region_overlay(
            rgba: &QByteArray,
            width: i32,
            height: i32,
            scale: f64,
            logical_x: f64,
            logical_y: f64,
            sub_geometries: &QString,
            title: &QString,
        ) -> bool;
        #[cxx_name = "spectacle_qt_main_present_capture"]
        #[allow(clippy::too_many_arguments)]
        fn present_capture(
            rgba: &QByteArray,
            width: i32,
            height: i32,
            scale: f64,
            logical_x: f64,
            logical_y: f64,
            sub_geometries: &QString,
            screen: &QString,
            title: &QString,
            show_viewer: bool,
            output_url: &QString,
            start_mode: i32,
        ) -> bool;
        #[cxx_name = "spectacle_qt_main_capture"]
        fn capture(
            grab_mode: i32,
            delay_ms: i64,
            include_pointer: bool,
            include_decorations: bool,
            include_shadow: bool,
            start_mode: i32,
        );
    }
}

pub fn set_no_notify(no_notify: bool) {
    qobject::set_no_notify_raw(no_notify);
}

pub fn set_desktop_file(name: &str) {
    qobject::set_desktop_file(&QString::from(name));
}

pub fn show_dialog() {
    qobject::show_dialog();
}

pub fn dialog_visible() -> bool {
    qobject::dialog_visible()
}

pub fn window_count() -> i32 {
    qobject::window_count()
}

pub fn process_events(max_ms: i32) {
    qobject::process_events(max_ms);
}

pub fn edit_existing(path: &str) -> bool {
    qobject::edit_existing(&QString::from(path))
}

pub fn start_recording(mode: i32, with_pointer: bool, output_url: &str) -> bool {
    qobject::start_recording(mode, with_pointer, &QString::from(output_url))
}

pub fn finish_recording() {
    qobject::finish_recording();
}

pub fn capture(
    grab_mode: i32,
    delay_ms: i64,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
    start_mode: i32,
) {
    qobject::capture(
        grab_mode,
        delay_ms,
        include_pointer,
        include_decorations,
        include_shadow,
        start_mode,
    );
}

pub fn apply_platform_modes(grab_modes: i32, shutter_modes: i32) {
    qobject::apply_platform_modes_raw(grab_modes, shutter_modes);
}

pub fn platform_is_wayland() -> bool {
    qobject::platform_is_wayland()
}

pub fn screen_entries() -> Vec<String> {
    let list = qobject::screen_entries_raw();
    list.iter().map(|s| s.to_string()).collect()
}

pub fn device_pixel_ratio() -> f64 {
    qobject::device_pixel_ratio_raw()
}

pub fn set_fake_recording(enabled: bool) {
    qobject::set_fake_recording(enabled);
}

pub fn set_capture_delay(remaining_ms: i32, progress: f64) {
    qobject::set_capture_delay(remaining_ms, progress);
}

pub fn capture_delay_begin() -> i32 {
    qobject::capture_delay_begin()
}

pub fn capture_delay_hide() {
    qobject::capture_delay_hide();
}

pub fn capture_delay_restore() {
    qobject::capture_delay_restore();
}

pub fn has_viewer_window() -> bool {
    qobject::has_viewer_window()
}

pub fn shutdown() {
    qobject::shutdown_raw();
}

pub fn cancel_screenshot() {
    qobject::cancel_screenshot();
}

pub fn keepalive_active() -> bool {
    qobject::keepalive_active_raw()
}

pub fn capture_activation_token() -> bool {
    qobject::capture_activation_token_raw()
}

pub fn show_error_message(message: &str, start_mode: i32) {
    let message = QString::from(message);
    qobject::show_error_message_raw(&message, start_mode);
}

#[allow(clippy::too_many_arguments)]
pub fn show_region_overlay(
    rgba: &[u8],
    width: u32,
    height: u32,
    scale: f64,
    logical_x: f64,
    logical_y: f64,
    sub_geometries: &str,
    title: &str,
) -> bool {
    let bytes = QByteArray::from(rgba);
    qobject::show_region_overlay(
        &bytes,
        width as i32,
        height as i32,
        scale,
        logical_x,
        logical_y,
        &QString::from(sub_geometries),
        &QString::from(title),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn present_capture(
    rgba: &[u8],
    width: u32,
    height: u32,
    scale: f64,
    logical_x: f64,
    logical_y: f64,
    sub_geometries: &str,
    screen: &str,
    title: &str,
    show_viewer: bool,
    output_url: &str,
    start_mode: i32,
) -> bool {
    let bytes = QByteArray::from(rgba);
    qobject::present_capture(
        &bytes,
        width as i32,
        height as i32,
        scale,
        logical_x,
        logical_y,
        &QString::from(sub_geometries),
        &QString::from(screen),
        &QString::from(title),
        show_viewer,
        &QString::from(output_url),
        start_mode,
    )
}
