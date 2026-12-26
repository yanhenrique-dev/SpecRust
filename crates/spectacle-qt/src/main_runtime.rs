//! F8.2: ponte do binário `spectacle` para janelas/core QML.
#![allow(unsafe_code)]

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    unsafe extern "C++" {
        include!("spectacle-qt/core_factory.h");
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
        fn start_recording(mode: i32, with_pointer: bool) -> bool;
        #[cxx_name = "spectacle_qt_main_finish_recording"]
        fn finish_recording();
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

pub fn start_recording(mode: i32, with_pointer: bool) -> bool {
    qobject::start_recording(mode, with_pointer)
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
