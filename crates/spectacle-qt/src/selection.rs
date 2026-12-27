//! QML bridge for `Selection` and `SelectionEditor` (port of
//! `src/Gui/Selection.*` and `SelectionEditor.*` on top of
//! `spectacle_domain::selection::SelectionEngine`).
//!
//! The singleton `SelectionEditor` owns a pure Rust `SelectionEngine` and a
//! C++-constructed `Selection` QObject child; all observable QML properties are
//! synchronized after each event.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::cell::RefCell;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QPointF, QRectF, QSizeF};
use spectacle_domain::geometry::{PointF, RectF};
use spectacle_domain::selection::{Key, Location, Modifiers, MouseButton, SelectionEngine};

use crate::config;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qpointf.h");
        type QPointF = cxx_qt_lib::QPointF;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qrectf.h");
        type QRectF = cxx_qt_lib::QRectF;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qsizef.h");
        type QSizeF = cxx_qt_lib::QSizeF;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/selection_factory.h");
        #[cxx_name = "spectacle_qt_create_selection_object"]
        fn create_selection_object() -> usize;
        #[cxx_name = "spectacle_qt_destroy_selection_object"]
        fn destroy_selection_object(selection: usize);
    }

    #[qenum(SelectionEditor)]
    enum Location {
        None,
        FollowMouse,
        TopLeft,
        Top,
        TopRight,
        Left,
        Inside,
        Right,
        BottomLeft,
        Bottom,
        BottomRight,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[namespace = "spectacle_qt"]
        #[qproperty(f64, x, READ, NOTIFY)]
        #[qproperty(f64, y, READ, NOTIFY)]
        #[qproperty(f64, width, READ, NOTIFY)]
        #[qproperty(f64, height, READ, NOTIFY)]
        #[qproperty(f64, left, READ, NOTIFY)]
        #[qproperty(f64, top, READ, NOTIFY)]
        #[qproperty(f64, right, READ, NOTIFY)]
        #[qproperty(f64, bottom, READ, NOTIFY)]
        #[qproperty(f64, horizontalCenter, READ, NOTIFY)]
        #[qproperty(f64, verticalCenter, READ, NOTIFY)]
        #[qproperty(QRectF, rect, READ, NOTIFY)]
        #[qproperty(QSizeF, size, READ, NOTIFY)]
        #[qproperty(bool, empty, READ, NOTIFY)]
        type Selection = super::SelectionRust;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(*mut Selection, selection, READ, CONSTANT)]
        #[qproperty(f64, devicePixelRatio, READ, NOTIFY)]
        #[qproperty(QRectF, screensRect, READ, NOTIFY)]
        #[qproperty(i32, dragLocation, READ, NOTIFY)]
        #[qproperty(QRectF, handlesRect, READ, NOTIFY)]
        #[qproperty(QPointF, mousePosition, READ, NOTIFY)]
        #[qproperty(bool, showMagnifier, READ, NOTIFY)]
        #[qproperty(i32, magnifierLocation, READ, NOTIFY)]
        type SelectionEditor = super::SelectionEditorRust;

        #[qsignal]
        fn accepted(self: Pin<&mut SelectionEditor>, rect: QRectF, actions: i32);

        #[qinvokable]
        #[cxx_name = "configureScreens"]
        fn configure_screens(
            self: Pin<&mut Self>,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
            dpr: f64,
        );

        #[qinvokable]
        #[cxx_name = "reset"]
        fn reset(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "forceReleaseCapture"]
        fn force_release_capture(self: Pin<&mut Self>, enabled: bool);

        #[qinvokable]
        #[cxx_name = "acceptSelection"]
        fn accept_selection(self: Pin<&mut Self>, actions: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "hoverMove"]
        fn hover_move(self: Pin<&mut Self>, x: f64, y: f64);

        #[qinvokable]
        #[cxx_name = "mousePress"]
        fn mouse_press(self: Pin<&mut Self>, x: f64, y: f64, button: i32, synthesized: bool);

        #[qinvokable]
        #[cxx_name = "mouseMove"]
        fn mouse_move(self: Pin<&mut Self>, x: f64, y: f64);

        #[qinvokable]
        #[cxx_name = "mouseRelease"]
        fn mouse_release(self: Pin<&mut Self>, button: i32);

        #[qinvokable]
        #[cxx_name = "mouseDoubleClick"]
        fn mouse_double_click(self: Pin<&mut Self>, button: i32);

        #[qinvokable]
        #[cxx_name = "keyPress"]
        fn key_press(self: Pin<&mut Self>, key: i32, shift: bool, alt: bool);

        #[qinvokable]
        #[cxx_name = "keyRelease"]
        fn key_release(self: Pin<&mut Self>, key: i32);

        #[qinvokable]
        #[cxx_name = "setSelectionRect"]
        fn set_selection_rect(self: Pin<&mut Self>, x: f64, y: f64, width: f64, height: f64);

        #[qinvokable]
        #[cxx_name = "cursorShape"]
        fn cursor_shape(&self) -> i32;
    }

    impl cxx_qt::Initialize for SelectionEditor {}
}

#[allow(non_snake_case)]
#[derive(Default)]
pub struct SelectionRust {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub horizontalCenter: f64,
    pub verticalCenter: f64,
    pub rect: QRectF,
    pub size: QSizeF,
    pub empty: bool,
}

pub struct SelectionEditorRust {
    pub selection: *mut qobject::Selection,
    engine: RefCell<SelectionEngine>,
    pub devicePixelRatio: f64,
    pub screensRect: QRectF,
    pub dragLocation: i32,
    pub handlesRect: QRectF,
    pub mousePosition: QPointF,
    pub showMagnifier: bool,
    pub magnifierLocation: i32,
}

impl Default for SelectionEditorRust {
    fn default() -> Self {
        let engine = SelectionEngine::new(config::selection_settings());
        let snapshot = engine.snapshot();
        Self {
            selection: std::ptr::null_mut(),
            devicePixelRatio: snapshot.device_pixel_ratio,
            screensRect: qrectf(snapshot.screens_rect),
            dragLocation: location_to_i32(snapshot.drag_location),
            handlesRect: qrectf(snapshot.handles_rect),
            mousePosition: qpointf(snapshot.mouse_position),
            showMagnifier: snapshot.show_magnifier,
            magnifierLocation: location_to_i32(snapshot.magnifier_location),
            engine: RefCell::new(engine),
        }
    }
}

impl Drop for SelectionEditorRust {
    fn drop(&mut self) {
        if !self.selection.is_null() {
            let raw = self.selection as usize;
            self.selection = std::ptr::null_mut();
            qobject::destroy_selection_object(raw);
        }
    }
}

fn qrectf(rect: RectF) -> QRectF {
    QRectF::new(rect.x, rect.y, rect.width, rect.height)
}

fn qpointf(point: PointF) -> QPointF {
    QPointF::new(point.x, point.y)
}

fn location_to_i32(location: Location) -> i32 {
    location as i32
}

fn button_from_i32(button: i32) -> MouseButton {
    match button {
        1 => MouseButton::Left,
        2 => MouseButton::Right,
        _ => MouseButton::Other,
    }
}

fn key_from_qt(key: i32) -> Key {
    match key {
        0x0100_0004 => Key::Return,
        0x0100_0005 => Key::Enter,
        0x0100_0012 => Key::Left,
        0x0100_0013 => Key::Up,
        0x0100_0014 => Key::Right,
        0x0100_0015 => Key::Down,
        0x0100_0020 => Key::Shift,
        _ => Key::Other,
    }
}

macro_rules! sync_prop {
    ($obj:ident, $getter:ident, $field:ident, $signal:ident, $value:expr) => {{
        let new_value = $value;
        if *$obj.$getter() != new_value {
            $obj.as_mut().rust_mut().$field = new_value;
            $obj.as_mut().$signal();
        }
    }};
}

fn sync_selection(mut sel: Pin<&mut qobject::Selection>, rect: RectF) {
    let qrect = qrectf(rect);
    let qsize = QSizeF::new(rect.width, rect.height);
    let empty = rect.is_empty();
    let horizontal_center = rect.x + rect.width / 2.0;
    let vertical_center = rect.y + rect.height / 2.0;
    sync_prop!(sel, x, x, x_changed, rect.x);
    sync_prop!(sel, y, y, y_changed, rect.y);
    sync_prop!(sel, width, width, width_changed, rect.width);
    sync_prop!(sel, height, height, height_changed, rect.height);
    sync_prop!(sel, left, left, left_changed, rect.left());
    sync_prop!(sel, top, top, top_changed, rect.top());
    sync_prop!(sel, right, right, right_changed, rect.right());
    sync_prop!(sel, bottom, bottom, bottom_changed, rect.bottom());
    sync_prop!(
        sel,
        horizontalCenter,
        horizontalCenter,
        horizontalCenter_changed,
        horizontal_center
    );
    sync_prop!(
        sel,
        verticalCenter,
        verticalCenter,
        verticalCenter_changed,
        vertical_center
    );
    sync_prop!(sel, rect, rect, rect_changed, qrect);
    sync_prop!(sel, size, size, size_changed, qsize);
    sync_prop!(sel, empty, empty, empty_changed, empty);
}

fn sync_editor(mut editor: Pin<&mut qobject::SelectionEditor>) {
    let snapshot = editor.as_mut().engine.borrow().snapshot();
    sync_prop!(
        editor,
        devicePixelRatio,
        devicePixelRatio,
        devicePixelRatio_changed,
        snapshot.device_pixel_ratio
    );
    sync_prop!(
        editor,
        screensRect,
        screensRect,
        screensRect_changed,
        qrectf(snapshot.screens_rect)
    );
    sync_prop!(
        editor,
        dragLocation,
        dragLocation,
        dragLocation_changed,
        location_to_i32(snapshot.drag_location)
    );
    sync_prop!(
        editor,
        handlesRect,
        handlesRect,
        handlesRect_changed,
        qrectf(snapshot.handles_rect)
    );
    sync_prop!(
        editor,
        mousePosition,
        mousePosition,
        mousePosition_changed,
        qpointf(snapshot.mouse_position)
    );
    sync_prop!(
        editor,
        showMagnifier,
        showMagnifier,
        showMagnifier_changed,
        snapshot.show_magnifier
    );
    sync_prop!(
        editor,
        magnifierLocation,
        magnifierLocation,
        magnifierLocation_changed,
        location_to_i32(snapshot.magnifier_location)
    );

    let selection_ptr = *editor.selection();
    if !selection_ptr.is_null() {
        // SAFETY: the Selection QObject is owned by this singleton, lives on
        // the same thread and is only destroyed in SelectionEditorRust::drop.
        let selection = unsafe { Pin::new_unchecked(&mut *selection_ptr) };
        sync_selection(selection, snapshot.rect);
    }
}

impl cxx_qt::Initialize for qobject::SelectionEditor {
    fn initialize(mut self: Pin<&mut Self>) {
        let ptr = qobject::create_selection_object() as *mut qobject::Selection;
        self.as_mut().rust_mut().selection = ptr;
        sync_editor(self);
    }
}

macro_rules! sync_settings {
    ($engine:expr) => {
        $engine.set_settings(crate::config::selection_settings());
    };
}

impl qobject::SelectionEditor {
    fn finish_accept(mut self: Pin<&mut Self>, accepted: Option<RectF>, actions: i32) {
        if let Some(rect) = accepted {
            let remembered = self.as_mut().engine.borrow_mut().take_remembered_rect();
            if let Some(rect) = remembered {
                config::store_remembered_selection_rect(rect);
            }
            sync_editor(self.as_mut());
            self.as_mut().accepted(qrectf(rect), actions);
        } else {
            sync_editor(self);
        }
    }

    pub fn configure_screens(
        mut self: Pin<&mut Self>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        dpr: f64,
    ) {
        self.as_mut()
            .engine
            .borrow_mut()
            .configure_screens(RectF::new(x, y, width, height), dpr);
        sync_editor(self);
    }

    pub fn reset(mut self: Pin<&mut Self>) {
        let remembered = config::remembered_selection_rect();
        {
            let this = self.as_mut();
            let mut engine = this.engine.borrow_mut();
            sync_settings!(engine);
            engine.reset(remembered);
        }
        sync_editor(self);
    }

    pub fn force_release_capture(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut()
            .engine
            .borrow_mut()
            .set_force_release_capture(enabled);
    }

    pub fn accept_selection(mut self: Pin<&mut Self>, actions: i32) -> bool {
        let accepted = {
            let this = self.as_mut();
            let mut engine = this.engine.borrow_mut();
            sync_settings!(engine);
            engine.accept_selection()
        };
        let accepted_any = accepted.is_some();
        self.finish_accept(accepted, actions);
        accepted_any
    }

    pub fn hover_move(mut self: Pin<&mut Self>, x: f64, y: f64) {
        self.as_mut()
            .engine
            .borrow_mut()
            .hover_move(PointF::new(x, y));
        sync_editor(self);
    }

    pub fn mouse_press(mut self: Pin<&mut Self>, x: f64, y: f64, button: i32, synthesized: bool) {
        {
            let this = self.as_mut();
            let mut engine = this.engine.borrow_mut();
            sync_settings!(engine);
            engine.mouse_press(PointF::new(x, y), button_from_i32(button), synthesized);
        }
        sync_editor(self);
    }

    pub fn mouse_move(mut self: Pin<&mut Self>, x: f64, y: f64) {
        {
            let this = self.as_mut();
            let mut engine = this.engine.borrow_mut();
            sync_settings!(engine);
            engine.mouse_move(PointF::new(x, y));
        }
        sync_editor(self);
    }

    pub fn mouse_release(mut self: Pin<&mut Self>, button: i32) {
        let accepted = self
            .as_mut()
            .engine
            .borrow_mut()
            .mouse_release(button_from_i32(button));
        self.finish_accept(accepted, 0);
    }

    pub fn mouse_double_click(mut self: Pin<&mut Self>, button: i32) {
        let accepted = self
            .as_mut()
            .engine
            .borrow_mut()
            .mouse_double_click(button_from_i32(button));
        self.finish_accept(accepted, 0);
    }

    pub fn key_press(mut self: Pin<&mut Self>, key: i32, shift: bool, alt: bool) {
        let accepted = {
            let this = self.as_mut();
            let mut engine = this.engine.borrow_mut();
            sync_settings!(engine);
            engine.key_press(key_from_qt(key), Modifiers { shift, alt })
        };
        self.finish_accept(accepted, 0);
    }

    pub fn key_release(mut self: Pin<&mut Self>, key: i32) {
        self.as_mut()
            .engine
            .borrow_mut()
            .key_release(key_from_qt(key));
        sync_editor(self);
    }

    pub fn set_selection_rect(mut self: Pin<&mut Self>, x: f64, y: f64, width: f64, height: f64) {
        self.as_mut()
            .engine
            .borrow_mut()
            .set_rect_xywh(x, y, width, height);
        sync_editor(self);
    }

    pub fn cursor_shape(&self) -> i32 {
        self.engine.borrow().cursor().qt_value()
    }
}
