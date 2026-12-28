//! Pure port of `src/Gui/Selection.cpp` and `src/Gui/SelectionEditor.cpp`
//! (Spectacle 6.8.80), without Qt. Coordinates are logical global coordinates;
//! the Qt/event adapter is responsible for mapping scene positions to logical
//! global positions (see `mapSceneToLogicalGlobalPoint` in the C++ source).
#![forbid(unsafe_code)]

use std::collections::HashSet;

use crate::geometry::{
    Axes, PointF, RectF, dpr_round, ellipse_contains_point, rect_adjusted_visually, rect_bounded,
    rect_clipped,
};

pub const HANDLE_RADIUS_MOUSE: f64 = 9.0;
pub const HANDLE_RADIUS_TOUCH: f64 = 12.0;
pub const MIN_SPACING_BETWEEN_HANDLES: f64 = 20.0;
pub const MAGNIFIER_LARGE_STEP: f64 = 15.0;

/// `SelectionEditor::Location` (values preserved; `Outside` is the
/// `FollowMouse` semantic alias used by the magnifier and by QML).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum Location {
    #[default]
    None = 0,
    Outside = 1,
    TopLeft = 2,
    Top = 3,
    TopRight = 4,
    Left = 5,
    Inside = 6,
    Right = 7,
    BottomLeft = 8,
    Bottom = 9,
    BottomRight = 10,
}

impl Location {
    pub const FOLLOW_MOUSE: Self = Self::Outside;
    pub const fn is_valid_magnifier(self) -> bool {
        !matches!(self, Self::None | Self::Inside)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Return,
    Enter,
    Up,
    Right,
    Down,
    Left,
    Shift,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub alt: bool,
}

/// Cursor requested by the event filter (`item->setCursor(...)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Cross,
    SizeFDiag,
    SizeBDiag,
    SizeVer,
    SizeHor,
    OpenHand,
    ClosedHand,
}

impl CursorShape {
    /// `Qt::CursorShape` numeric value, for the Qt adapter.
    pub const fn qt_value(self) -> i32 {
        match self {
            Self::Cross => 2,
            Self::SizeVer => 5,
            Self::SizeHor => 6,
            Self::SizeBDiag => 7,
            Self::SizeFDiag => 8,
            Self::OpenHand => 17,
            Self::ClosedHand => 18,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowMagnifierMode {
    Never,
    Always,
    ShiftHeld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RememberSelectionRect {
    Never,
    Always,
    UntilClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionSettings {
    pub show_magnifier: ShowMagnifierMode,
    pub use_release_to_capture: bool,
    pub remember_selection_rect: RememberSelectionRect,
}

impl Default for SelectionSettings {
    fn default() -> Self {
        Self {
            show_magnifier: ShowMagnifierMode::ShiftHeld,
            use_release_to_capture: false,
            remember_selection_rect: RememberSelectionRect::UntilClosed,
        }
    }
}

/// `QRectF::toAlignedRect()` for a normalized rect (used when persisting
/// `rememberSelectionRect == Always`).
pub fn to_aligned_rect(rect: RectF) -> RectF {
    let x = rect.x.floor();
    let y = rect.y.floor();
    let right = (rect.x + rect.width).ceil();
    let bottom = (rect.y + rect.height).ceil();
    RectF::new(x, y, right - x, bottom - y)
}

fn translated(rect: RectF, dx: f64, dy: f64) -> RectF {
    RectF::new(rect.x + dx, rect.y + dy, rect.width, rect.height)
}

fn sub_points(a: PointF, b: PointF) -> PointF {
    PointF::new(a.x - b.x, a.y - b.y)
}

fn add_points(a: PointF, b: PointF) -> PointF {
    PointF::new(a.x + b.x, a.y + b.y)
}

/// Snapshot of all observable editor state, used to sync the QML wrapper.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionEditorSnapshot {
    pub rect: RectF,
    pub device_pixel_ratio: f64,
    pub screens_rect: RectF,
    pub drag_location: Location,
    pub handles_rect: RectF,
    pub mouse_position: PointF,
    pub show_magnifier: bool,
    pub magnifier_location: Location,
    pub handle_positions: [PointF; 8],
    pub cursor: CursorShape,
    pub last_drag_location: Location,
    pub show_magnifier_mode: ShowMagnifierMode,
}

#[derive(Debug, Clone)]
pub struct SelectionEngine {
    screens_rect: RectF,
    device_pixel_ratio: f64,
    device_pixel: f64,
    selection: RectF,
    start_pos: PointF,
    initial_top_left: PointF,
    initial_mouse_offset: PointF,
    drag_location: Location,
    last_drag_location: Location,
    mouse_pos: PointF,
    show_magnifier: bool,
    magnifier_location: Location,
    disable_arrow_keys: bool,
    pressed_keys: HashSet<Key>,
    handle_positions: [PointF; 8],
    handles_rect: RectF,
    handle_radius: f64,
    force_release_capture: bool,
    settings: SelectionSettings,
    remembered_rect: Option<RectF>,
    cursor: CursorShape,
}

impl Default for SelectionEngine {
    fn default() -> Self {
        Self::new(SelectionSettings::default())
    }
}

impl SelectionEngine {
    pub fn new(settings: SelectionSettings) -> Self {
        let mut engine = Self {
            screens_rect: RectF::default(),
            device_pixel_ratio: 1.0,
            device_pixel: 1.0,
            selection: RectF::default(),
            start_pos: PointF::default(),
            initial_top_left: PointF::default(),
            initial_mouse_offset: PointF::default(),
            drag_location: Location::None,
            last_drag_location: Location::None,
            mouse_pos: PointF::default(),
            show_magnifier: settings.show_magnifier == ShowMagnifierMode::Always,
            magnifier_location: Location::FOLLOW_MOUSE,
            disable_arrow_keys: false,
            pressed_keys: HashSet::new(),
            handle_positions: [PointF::default(); 8],
            handles_rect: RectF::default(),
            handle_radius: HANDLE_RADIUS_MOUSE,
            force_release_capture: false,
            settings,
            remembered_rect: None,
            cursor: CursorShape::Cross,
        };
        engine.update_handle_positions();
        engine
    }

    // -- Observable state -------------------------------------------------

    pub fn rect(&self) -> RectF {
        self.selection
    }
    pub fn x(&self) -> f64 {
        self.selection.x
    }
    pub fn y(&self) -> f64 {
        self.selection.y
    }
    pub fn width(&self) -> f64 {
        self.selection.width
    }
    pub fn height(&self) -> f64 {
        self.selection.height
    }
    pub fn left(&self) -> f64 {
        self.selection.left()
    }
    pub fn top(&self) -> f64 {
        self.selection.top()
    }
    pub fn right(&self) -> f64 {
        self.selection.right()
    }
    pub fn bottom(&self) -> f64 {
        self.selection.bottom()
    }
    pub fn horizontal_center(&self) -> f64 {
        self.selection.x + self.selection.width / 2.0
    }
    pub fn vertical_center(&self) -> f64 {
        self.selection.y + self.selection.height / 2.0
    }
    pub fn size(&self) -> (f64, f64) {
        (self.selection.width, self.selection.height)
    }
    pub fn is_empty(&self) -> bool {
        self.selection.is_empty()
    }
    pub fn contains(&self, point: PointF) -> bool {
        self.selection.contains_point(point)
    }
    pub fn normalized(&self) -> RectF {
        self.selection.normalized()
    }

    pub fn device_pixel_ratio(&self) -> f64 {
        self.device_pixel_ratio
    }
    pub fn device_pixel(&self) -> f64 {
        self.device_pixel
    }
    pub fn screens_rect(&self) -> RectF {
        self.screens_rect
    }
    pub fn drag_location(&self) -> Location {
        self.drag_location
    }
    pub fn last_drag_location(&self) -> Location {
        self.last_drag_location
    }
    pub fn handles_rect(&self) -> RectF {
        self.handles_rect
    }
    pub fn handle_positions(&self) -> [PointF; 8] {
        self.handle_positions
    }
    pub fn mouse_position(&self) -> PointF {
        self.mouse_pos
    }
    pub fn show_magnifier(&self) -> bool {
        self.show_magnifier
    }
    pub fn magnifier_location(&self) -> Location {
        self.magnifier_location
    }
    pub fn force_release_capture(&self) -> bool {
        self.force_release_capture
    }
    pub fn cursor(&self) -> CursorShape {
        self.cursor
    }
    pub fn settings(&self) -> SelectionSettings {
        self.settings
    }
    pub fn remembered_rect(&self) -> Option<RectF> {
        self.remembered_rect
    }
    pub fn take_remembered_rect(&mut self) -> Option<RectF> {
        self.remembered_rect.take()
    }

    pub fn snapshot(&self) -> SelectionEditorSnapshot {
        SelectionEditorSnapshot {
            rect: self.selection,
            device_pixel_ratio: self.device_pixel_ratio,
            screens_rect: self.screens_rect,
            drag_location: self.drag_location,
            handles_rect: self.handles_rect,
            mouse_position: self.mouse_pos,
            show_magnifier: self.show_magnifier,
            magnifier_location: self.magnifier_location,
            handle_positions: self.handle_positions,
            cursor: self.cursor,
            last_drag_location: self.last_drag_location,
            show_magnifier_mode: self.settings.show_magnifier,
        }
    }

    // -- Configuration / reset -------------------------------------------

    pub fn set_settings(&mut self, settings: SelectionSettings) {
        self.settings = settings;
    }

    /// Update the logical screens rect and DPR (the caller maps window
    /// geometries with `Geometry::mapFromPlatformRect(window->geometry(), dpr)`
    /// like `SelectionEditor::reset()`).
    pub fn configure_screens(&mut self, screens_rect: RectF, dpr: f64) {
        self.screens_rect = screens_rect;
        let dpr = if dpr > 0.0 && dpr.is_finite() {
            dpr
        } else {
            1.0
        };
        self.device_pixel_ratio = dpr;
        self.device_pixel = 1.0 / dpr;
    }

    /// Apply the `rememberSelectionRect` rules of `SelectionEditor::reset()`
    /// using the already configured screens rect/DPR.
    pub fn reset(&mut self, remembered: RectF) -> bool {
        match self.settings.remember_selection_rect {
            RememberSelectionRect::Never => {
                self.set_rect(RectF::default());
            }
            RememberSelectionRect::Always => {
                let mut rect = remembered;
                if rect.width < 0.0 || rect.height < 0.0 {
                    rect = RectF::new(0.0, 0.0, 0.0, 0.0);
                }
                self.set_rect(rect);
            }
            RememberSelectionRect::UntilClosed => {}
        }
        false
    }

    pub fn set_force_release_capture(&mut self, enabled: bool) {
        self.force_release_capture = enabled;
    }

    // -- Selection rect API (Selection.cpp) --------------------------------

    fn set_rect_oriented(&mut self, new_rect: RectF, orientations: Axes) -> bool {
        let old_rect = self.selection;
        let bounds = self.screens_rect;
        self.selection = rect_clipped(new_rect, bounds, orientations);
        if self.selection != old_rect {
            self.update_handle_positions();
            true
        } else {
            false
        }
    }

    /// `Selection::setRect(const QRectF &)`: normalizes then clips.
    pub fn set_rect(&mut self, rect: RectF) -> bool {
        self.set_rect_oriented(rect.normalized(), Axes::BOTH)
    }

    pub fn set_rect_xywh(&mut self, x: f64, y: f64, w: f64, h: f64) -> bool {
        self.set_rect(RectF::new(x, y, w, h))
    }

    pub fn set_x(&mut self, x: f64) -> bool {
        let mut r = self.selection;
        r.move_left(x);
        self.set_rect_oriented(r, Axes::HORIZONTAL)
    }

    pub fn set_y(&mut self, y: f64) -> bool {
        let mut r = self.selection;
        r.move_top(y);
        self.set_rect_oriented(r, Axes::VERTICAL)
    }

    pub fn set_width(&mut self, w: f64) -> bool {
        let mut r = self.selection;
        r.width = w;
        self.set_rect_oriented(r.normalized(), Axes::HORIZONTAL)
    }

    pub fn set_height(&mut self, h: f64) -> bool {
        let mut r = self.selection;
        r.height = h;
        self.set_rect_oriented(r.normalized(), Axes::VERTICAL)
    }

    pub fn set_left(&mut self, l: f64) -> bool {
        let mut r = self.selection;
        r.set_left(l);
        self.set_rect_oriented(r.normalized(), Axes::HORIZONTAL)
    }

    pub fn set_top(&mut self, t: f64) -> bool {
        let mut r = self.selection;
        r.set_top(t);
        self.set_rect_oriented(r.normalized(), Axes::VERTICAL)
    }

    pub fn set_right(&mut self, rgt: f64) -> bool {
        let mut r = self.selection;
        r.set_right(rgt);
        self.set_rect_oriented(r.normalized(), Axes::HORIZONTAL)
    }

    pub fn set_bottom(&mut self, b: f64) -> bool {
        let mut r = self.selection;
        r.set_bottom(b);
        self.set_rect_oriented(r.normalized(), Axes::VERTICAL)
    }

    pub fn set_horizontal_center(&mut self, hc: f64) -> bool {
        let x = hc - self.selection.width / 2.0;
        if x == self.selection.x {
            return false;
        }
        self.set_x(x)
    }

    pub fn set_vertical_center(&mut self, vc: f64) -> bool {
        let y = vc - self.selection.height / 2.0;
        if y == self.selection.y {
            return false;
        }
        self.set_y(y)
    }

    pub fn move_to(&mut self, x: f64, y: f64) -> bool {
        let mut r = self.selection;
        r.x = x;
        r.y = y;
        self.set_rect_oriented(r, Axes::BOTH)
    }

    // -- Handles / hit testing (SelectionEditorPrivate) --------------------

    /// Port of `SelectionEditorPrivate::updateHandlePositions()`.
    pub fn update_handle_positions(&mut self) -> RectF {
        let left = self.selection.left();
        let center_x = self.horizontal_center();
        let right = self.selection.right();
        let top = self.selection.top();
        let center_y = self.vertical_center();
        let bottom = self.selection.bottom();

        let mut offset = 0.0;
        let mut offset_top = 0.0;
        let mut offset_right = 0.0;
        let mut offset_bottom = 0.0;
        let mut offset_left = 0.0;

        let min_drag_handle_space = 4.0 * self.handle_radius + 2.0 * MIN_SPACING_BETWEEN_HANDLES;
        let min_edge_length = self.selection.width.min(self.selection.height);
        if min_edge_length < min_drag_handle_space {
            offset = (min_drag_handle_space - min_edge_length) / 2.0;
        } else {
            let translated_screens_rect = translated(
                self.screens_rect,
                -self.screens_rect.top_left().x,
                -self.screens_rect.top_left().y,
            );
            offset_top = top - translated_screens_rect.top() - self.handle_radius;
            offset_top = if offset_top >= 0.0 { 0.0 } else { offset_top };
            offset_right =
                translated_screens_rect.right() - right - self.handle_radius + self.device_pixel;
            offset_right = if offset_right >= 0.0 {
                0.0
            } else {
                offset_right
            };
            offset_bottom =
                translated_screens_rect.bottom() - bottom - self.handle_radius + self.device_pixel;
            offset_bottom = if offset_bottom >= 0.0 {
                0.0
            } else {
                offset_bottom
            };
            offset_left = left - translated_screens_rect.left() - self.handle_radius;
            offset_left = if offset_left >= 0.0 { 0.0 } else { offset_left };
        }

        self.handle_positions[0] =
            PointF::new(left - offset - offset_left, top - offset - offset_top);
        self.handle_positions[1] =
            PointF::new(right + offset + offset_right, top - offset - offset_top);
        self.handle_positions[2] = PointF::new(
            right + offset + offset_right,
            bottom + offset + offset_bottom,
        );
        self.handle_positions[3] =
            PointF::new(left - offset - offset_left, bottom + offset + offset_bottom);
        self.handle_positions[4] = PointF::new(center_x, top - offset - offset_top);
        self.handle_positions[5] = PointF::new(right + offset + offset_right, center_y);
        self.handle_positions[6] = PointF::new(center_x, bottom + offset + offset_bottom);
        self.handle_positions[7] = PointF::new(left - offset - offset_left, center_y);

        let radius_offset = PointF::new(self.handle_radius, self.handle_radius);
        let top_left = sub_points(self.handle_positions[0], radius_offset);
        let bottom_right = add_points(self.handle_positions[2], radius_offset);
        self.handles_rect = RectF::new(
            top_left.x,
            top_left.y,
            bottom_right.x - top_left.x,
            bottom_right.y - top_left.y,
        );
        self.handles_rect
    }

    /// Port of `SelectionEditorPrivate::mouseLocation()`.
    pub fn mouse_location(&self, pos: PointF) -> Location {
        if self.selection.is_empty() {
            return Location::Outside;
        }
        let r = self.handle_radius;
        let handle_rect = RectF::new(-r, -r, r * 2.0, r * 2.0);
        let hits = |index: usize| -> bool {
            let p = self.handle_positions[index];
            ellipse_contains_point(translated(handle_rect, p.x, p.y), pos)
        };
        if hits(0) {
            return Location::TopLeft;
        }
        if hits(1) {
            return Location::TopRight;
        }
        if hits(2) {
            return Location::BottomRight;
        }
        if hits(3) {
            return Location::BottomLeft;
        }
        if hits(4) {
            return Location::Top;
        }
        if hits(5) {
            return Location::Right;
        }
        if hits(6) {
            return Location::Bottom;
        }
        if hits(7) {
            return Location::Left;
        }

        let rect = self.selection.normalized();
        if rect.width >= 100.0 && rect.height >= 100.0 {
            if rect
                .adjusted(0.0, -r, 0.0, -rect.height + r)
                .contains_point(pos)
            {
                return Location::Top;
            }
            if rect
                .adjusted(0.0, rect.height - r, 0.0, r)
                .contains_point(pos)
            {
                return Location::Bottom;
            }
            if rect
                .adjusted(-r, 0.0, -rect.width + r, 0.0)
                .contains_point(pos)
            {
                return Location::Left;
            }
            if rect
                .adjusted(rect.width - r, 0.0, r, 0.0)
                .contains_point(pos)
            {
                return Location::Right;
            }
        }
        if rect.contains_point(pos) {
            return Location::Inside;
        }
        Location::Outside
    }

    fn determine_initial_mouse_offset(&self) -> PointF {
        let rect = self.selection;
        match self.drag_location {
            Location::TopLeft => sub_points(self.mouse_pos, rect.top_left()),
            Location::TopRight => sub_points(self.mouse_pos, PointF::new(rect.right(), rect.top())),
            Location::BottomRight => {
                sub_points(self.mouse_pos, PointF::new(rect.right(), rect.bottom()))
            }
            Location::BottomLeft => {
                sub_points(self.mouse_pos, PointF::new(rect.left(), rect.bottom()))
            }
            Location::Top => sub_points(self.mouse_pos, PointF::new(0.0, rect.top())),
            Location::Bottom => sub_points(self.mouse_pos, PointF::new(0.0, rect.bottom())),
            Location::Left => sub_points(self.mouse_pos, PointF::new(rect.left(), 0.0)),
            Location::Right => sub_points(self.mouse_pos, PointF::new(rect.right(), 0.0)),
            _ => PointF::default(),
        }
    }

    pub fn cursor_for_location(location: Location) -> CursorShape {
        match location {
            Location::Outside | Location::None => CursorShape::Cross,
            Location::TopLeft | Location::BottomRight => CursorShape::SizeFDiag,
            Location::TopRight | Location::BottomLeft => CursorShape::SizeBDiag,
            Location::Top | Location::Bottom => CursorShape::SizeVer,
            Location::Left | Location::Right => CursorShape::SizeHor,
            Location::Inside => CursorShape::OpenHand,
        }
    }

    // -- Events ------------------------------------------------------------

    pub fn hover_move(&mut self, pos: PointF) {
        self.mouse_pos = pos;
        let location = self.mouse_location(pos);
        self.cursor = Self::cursor_for_location(location);
    }

    fn set_drag_location(&mut self, location: Location) {
        if self.drag_location == location {
            return;
        }
        self.last_drag_location = self.drag_location;
        self.drag_location = location;
    }

    fn set_show_magnifier(&mut self, show: bool) {
        let show = (show || self.settings.show_magnifier == ShowMagnifierMode::Always)
            && self.settings.show_magnifier != ShowMagnifierMode::Never
            && self.magnifier_location.is_valid_magnifier();
        self.show_magnifier = show;
    }

    fn update_show_magnifier(&mut self) {
        self.set_show_magnifier(self.show_magnifier);
    }

    fn set_magnifier_location(&mut self, location: Location) {
        if self.magnifier_location == location {
            return;
        }
        self.magnifier_location = location;
        // If valid, move then show; else hide then move (C++ order).
        if location.is_valid_magnifier() {
            self.update_show_magnifier();
        } else {
            self.set_show_magnifier(false);
        }
    }

    /// Port of `SelectionEditor::mousePressEvent` (positions already mapped to
    /// logical global coordinates).
    pub fn mouse_press(&mut self, pos: PointF, button: MouseButton, synthesized: bool) {
        self.handle_radius = if synthesized {
            HANDLE_RADIUS_TOUCH
        } else {
            HANDLE_RADIUS_MOUSE
        };
        if !matches!(button, MouseButton::Left | MouseButton::Right) {
            return;
        }
        if button == MouseButton::Right {
            self.set_rect(RectF::default());
        }
        self.mouse_pos = pos;
        let location = self.mouse_location(pos);
        self.set_drag_location(location);
        self.set_magnifier_location(location);
        self.initial_mouse_offset = self.determine_initial_mouse_offset();
        self.disable_arrow_keys = true;

        match location {
            Location::Outside => {
                self.start_pos = pos;
            }
            Location::Inside => {
                self.start_pos = pos;
                self.initial_top_left = self.selection.top_left();
                self.cursor = CursorShape::ClosedHand;
            }
            Location::Top | Location::Left | Location::TopLeft => {
                self.start_pos = PointF::new(self.selection.right(), self.selection.bottom());
            }
            Location::Bottom | Location::Right | Location::BottomRight => {
                self.start_pos = self.selection.top_left();
            }
            Location::TopRight => {
                self.start_pos = PointF::new(self.selection.left(), self.selection.bottom());
            }
            Location::BottomLeft => {
                self.start_pos = PointF::new(self.selection.right(), self.selection.top());
            }
            Location::None => {}
        }
    }

    /// Port of `SelectionEditor::mouseMoveEvent`.
    pub fn mouse_move(&mut self, pos: PointF) {
        self.mouse_pos = pos;
        self.set_magnifier_location(self.drag_location);
        let dp = self.device_pixel;
        match self.drag_location {
            Location::None => {
                let location = self.mouse_location(pos);
                self.cursor = Self::cursor_for_location(location);
            }
            Location::TopLeft
            | Location::TopRight
            | Location::BottomRight
            | Location::BottomLeft => {
                let adjusted = sub_points(self.mouse_pos, self.initial_mouse_offset);
                let after_x = adjusted.x >= self.start_pos.x;
                let after_y = adjusted.y >= self.start_pos.y;
                let x = if after_x {
                    self.start_pos.x
                } else {
                    adjusted.x
                };
                let y = if after_y {
                    self.start_pos.y
                } else {
                    adjusted.y
                };
                let w = (adjusted.x - self.start_pos.x).abs() + if after_x { dp } else { 0.0 };
                let h = (adjusted.y - self.start_pos.y).abs() + if after_y { dp } else { 0.0 };
                self.set_rect_xywh(x, y, w, h);
            }
            Location::Outside => {
                let x = self.mouse_pos.x.min(self.start_pos.x);
                let y = self.mouse_pos.y.min(self.start_pos.y);
                let w = (self.mouse_pos.x - self.start_pos.x).abs() + dp;
                let h = (self.mouse_pos.y - self.start_pos.y).abs() + dp;
                self.set_rect_xywh(x, y, w, h);
            }
            Location::Top | Location::Bottom => {
                let adjusted = sub_points(self.mouse_pos, self.initial_mouse_offset);
                let after_y = adjusted.y >= self.start_pos.y;
                let y = if after_y {
                    self.start_pos.y
                } else {
                    adjusted.y
                };
                let h = (adjusted.y - self.start_pos.y).abs() + if after_y { dp } else { 0.0 };
                let x = self.selection.x;
                let w = self.selection.width;
                self.set_rect_xywh(x, y, w, h);
            }
            Location::Right | Location::Left => {
                let adjusted = sub_points(self.mouse_pos, self.initial_mouse_offset);
                let after_x = adjusted.x >= self.start_pos.x;
                let x = if after_x {
                    self.start_pos.x
                } else {
                    adjusted.x
                };
                let w = (adjusted.x - self.start_pos.x).abs() + if after_x { dp } else { 0.0 };
                let y = self.selection.y;
                let h = self.selection.height;
                self.set_rect_xywh(x, y, w, h);
            }
            Location::Inside => {
                let new_rect = RectF::new(
                    self.mouse_pos.x - self.start_pos.x + self.initial_top_left.x,
                    self.mouse_pos.y - self.start_pos.y + self.initial_top_left.y,
                    self.selection.width,
                    self.selection.height,
                );
                let bounded = rect_bounded(new_rect, self.screens_rect, Axes::BOTH);
                self.set_rect(bounded);
            }
        }
    }

    /// Port of `SelectionEditor::mouseReleaseEvent`. Returns the accepted
    /// rect when release-to-capture finishes the selection.
    pub fn mouse_release(&mut self, button: MouseButton) -> Option<RectF> {
        let mut accepted = None;
        if matches!(button, MouseButton::Left | MouseButton::Right) {
            if self.drag_location == Location::Outside
                && (self.settings.use_release_to_capture || self.force_release_capture)
            {
                accepted = self.accept_selection();
            } else {
                self.disable_arrow_keys = false;
                if self.drag_location == Location::Inside {
                    self.cursor = CursorShape::OpenHand;
                }
            }
        }
        self.set_drag_location(Location::None);
        self.set_magnifier_location(Location::FOLLOW_MOUSE);
        self.initial_mouse_offset = PointF::default();
        accepted
    }

    /// Port of `SelectionEditor::mouseDoubleClickEvent`.
    pub fn mouse_double_click(&mut self, button: MouseButton) -> Option<RectF> {
        let mut accepted = None;
        if button == MouseButton::Left
            && (self.selection.contains_point(self.mouse_pos) || self.selection.is_empty())
        {
            accepted = self.accept_selection();
        }
        self.set_magnifier_location(Location::FOLLOW_MOUSE);
        accepted
    }

    /// Port of `SelectionEditorPrivate::handleArrowKey()`.
    fn handle_arrow_key(&mut self, key: Key, modifiers: Modifiers) {
        if self.disable_arrow_keys {
            return;
        }
        let modify_size = modifiers.alt;
        let step = if modifiers.shift {
            self.device_pixel
        } else {
            dpr_round(MAGNIFIER_LARGE_STEP, self.device_pixel_ratio)
        };
        let mut selection_rect = self.selection;

        let left_arrow = key == Key::Left
            || (self.pressed_keys.contains(&Key::Left) && !self.pressed_keys.contains(&Key::Right));
        let right_arrow = key == Key::Right
            || (self.pressed_keys.contains(&Key::Right) && !self.pressed_keys.contains(&Key::Left));
        let up_arrow = key == Key::Up
            || (self.pressed_keys.contains(&Key::Up) && !self.pressed_keys.contains(&Key::Down));
        let down_arrow = key == Key::Down
            || (self.pressed_keys.contains(&Key::Down) && !self.pressed_keys.contains(&Key::Up));

        let br_mag = modify_size || self.selection.width == 0.0 || self.selection.height == 0.0;
        let mut mag_location = Location::None;

        if left_arrow {
            mag_location = Location::Left;
            if modify_size {
                selection_rect = rect_adjusted_visually(selection_rect, 0.0, 0.0, -step, 0.0);
            } else {
                selection_rect.x -= step;
            }
        }
        if right_arrow {
            mag_location = Location::Right;
            if modify_size {
                selection_rect = rect_adjusted_visually(selection_rect, 0.0, 0.0, step, 0.0);
            } else {
                selection_rect.x += step;
            }
        }
        if up_arrow {
            mag_location = match mag_location {
                Location::Left => Location::TopLeft,
                Location::Right => Location::TopRight,
                _ => Location::Top,
            };
            if modify_size {
                selection_rect = rect_adjusted_visually(selection_rect, 0.0, 0.0, 0.0, -step);
            } else {
                selection_rect.y -= step;
            }
        }
        if down_arrow {
            mag_location = match mag_location {
                Location::Left => Location::BottomLeft,
                Location::Right => Location::BottomRight,
                _ => Location::Bottom,
            };
            if modify_size {
                selection_rect = rect_adjusted_visually(selection_rect, 0.0, 0.0, 0.0, step);
            } else {
                selection_rect.y += step;
            }
        }
        self.set_magnifier_location(if br_mag {
            Location::BottomRight
        } else {
            mag_location
        });
        if modify_size {
            self.set_rect(selection_rect);
        } else {
            let bounded = rect_bounded(selection_rect, self.screens_rect, Axes::BOTH);
            self.set_rect(bounded);
        }
    }

    /// Port of `SelectionEditor::keyPressEvent`.
    pub fn key_press(&mut self, key: Key, modifiers: Modifiers) -> Option<RectF> {
        self.pressed_keys.insert(key);
        let mut accepted = None;
        match key {
            Key::Return | Key::Enter => {
                accepted = self.accept_selection();
            }
            Key::Up | Key::Right | Key::Down | Key::Left => {
                self.handle_arrow_key(key, modifiers);
                self.set_show_magnifier(modifiers.shift);
            }
            Key::Shift => self.set_show_magnifier(true),
            Key::Other => {}
        }
        accepted
    }

    /// Port of `SelectionEditor::keyReleaseEvent`.
    pub fn key_release(&mut self, key: Key) {
        self.pressed_keys.remove(&key);
        if key == Key::Shift {
            self.set_show_magnifier(false);
        }
    }

    /// Port of `SelectionEditor::acceptSelection()`.
    pub fn accept_selection(&mut self) -> Option<RectF> {
        if self.screens_rect.is_empty() {
            return None;
        }
        let mut selection_rect = self.selection.normalized();
        if self.settings.remember_selection_rect == RememberSelectionRect::Always {
            self.remembered_rect = Some(to_aligned_rect(selection_rect));
        }
        if selection_rect.is_empty() {
            selection_rect = self.screens_rect;
        }
        Some(selection_rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Axes, PointF, RectF, rect_adjusted_visually};

    fn engine_with(settings: SelectionSettings) -> SelectionEngine {
        let mut e = SelectionEngine::new(settings);
        e.configure_screens(RectF::new(0.0, 0.0, 1000.0, 800.0), 1.0);
        e
    }

    fn default_engine() -> SelectionEngine {
        engine_with(SelectionSettings::default())
    }

    fn mods(shift: bool, alt: bool) -> Modifiers {
        Modifiers { shift, alt }
    }

    #[test]
    fn selection_property_setters_clip_to_screens_and_normalize() {
        let mut e = default_engine();
        assert!(e.is_empty());
        assert!(e.set_rect_xywh(100.0, 100.0, 200.0, 150.0));
        assert_eq!(e.rect(), RectF::new(100.0, 100.0, 200.0, 150.0));
        assert_eq!((e.horizontal_center(), e.vertical_center()), (200.0, 175.0));
        assert_eq!(e.size(), (200.0, 150.0));
        assert!(e.contains(PointF::new(150.0, 150.0)));

        e.set_left(150.0);
        assert_eq!(e.rect(), RectF::new(150.0, 100.0, 150.0, 150.0));
        e.set_right(350.0);
        assert_eq!(e.rect(), RectF::new(150.0, 100.0, 200.0, 150.0));
        e.set_width(100.0);
        assert_eq!(e.rect(), RectF::new(150.0, 100.0, 100.0, 150.0));
        e.set_height(50.0);
        assert_eq!(e.rect(), RectF::new(150.0, 100.0, 100.0, 50.0));
        e.set_horizontal_center(500.0);
        assert_eq!(e.rect(), RectF::new(450.0, 100.0, 100.0, 50.0));
        e.set_vertical_center(400.0);
        assert_eq!(e.rect(), RectF::new(450.0, 375.0, 100.0, 50.0));
        e.move_to(10.0, 20.0);
        assert_eq!(e.rect(), RectF::new(10.0, 20.0, 100.0, 50.0));

        // Clipping against screensRect and normalization.
        e.set_rect(RectF::new(-50.0, -50.0, 100.0, 100.0));
        assert_eq!(e.rect(), RectF::new(0.0, 0.0, 50.0, 50.0));
        e.set_rect(RectF::new(900.0, 700.0, 300.0, 300.0));
        assert_eq!(e.rect(), RectF::new(900.0, 700.0, 100.0, 100.0));
        e.set_rect_xywh(200.0, 200.0, -100.0, -50.0);
        assert_eq!(e.rect(), RectF::new(100.0, 150.0, 100.0, 50.0));
        e.set_width(-20.0);
        assert_eq!(e.rect(), RectF::new(80.0, 150.0, 20.0, 50.0));

        // Same-value assignments do not report a change.
        assert!(!e.set_rect(e.rect()));
        assert!(!e.set_x(e.x()));
        assert!(!e.set_horizontal_center(e.horizontal_center()));
        assert!(!e.set_vertical_center(e.vertical_center()));
    }

    #[test]
    fn handles_rect_matches_cpp_update_handle_positions() {
        let mut e = default_engine();
        e.set_rect_xywh(100.0, 100.0, 200.0, 200.0);
        let p = e.handle_positions();
        assert_eq!(p[0], PointF::new(100.0, 100.0));
        assert_eq!(p[1], PointF::new(300.0, 100.0));
        assert_eq!(p[2], PointF::new(300.0, 300.0));
        assert_eq!(p[3], PointF::new(100.0, 300.0));
        assert_eq!(p[4], PointF::new(200.0, 100.0));
        assert_eq!(p[5], PointF::new(300.0, 200.0));
        assert_eq!(p[6], PointF::new(200.0, 300.0));
        assert_eq!(p[7], PointF::new(100.0, 200.0));
        assert_eq!(e.handles_rect(), RectF::new(91.0, 91.0, 218.0, 218.0));

        // Small rectangle: handles free-float (minDragHandleSpace = 4*9 + 2*20 = 76).
        e.set_rect_xywh(100.0, 100.0, 40.0, 200.0);
        let p = e.handle_positions();
        assert_eq!(p[0], PointF::new(82.0, 82.0));
        assert_eq!(p[1], PointF::new(158.0, 82.0));
        assert_eq!(p[2], PointF::new(158.0, 318.0));
        assert_eq!(p[3], PointF::new(82.0, 318.0));
        assert_eq!(p[4], PointF::new(120.0, 82.0));
        assert_eq!(p[5], PointF::new(158.0, 200.0));
        assert_eq!(p[6], PointF::new(120.0, 318.0));
        assert_eq!(p[7], PointF::new(82.0, 200.0));
        assert_eq!(e.handles_rect(), RectF::new(73.0, 73.0, 94.0, 254.0));

        // Near screen edge: handles are pushed inside the rectangle.
        e.configure_screens(RectF::new(0.0, 0.0, 1000.0, 1000.0), 1.0);
        e.set_rect_xywh(2.0, 2.0, 100.0, 100.0);
        let p = e.handle_positions();
        assert_eq!(p[0], PointF::new(9.0, 9.0));
        assert_eq!(p[2], PointF::new(102.0, 102.0));
        assert_eq!(e.handles_rect(), RectF::new(0.0, 0.0, 111.0, 111.0));
    }

    #[test]
    fn mouse_drag_outside_creates_selection_and_release_to_capture() {
        let mut e = default_engine();
        e.mouse_press(PointF::new(100.0, 100.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Outside);
        assert_eq!(e.mouse_position(), PointF::new(100.0, 100.0));
        assert_eq!(e.last_drag_location(), Location::None);
        e.mouse_move(PointF::new(300.0, 250.0));
        // width/height add devicePixel (1 / dpr) like the C++.
        assert_eq!(e.rect(), RectF::new(100.0, 100.0, 201.0, 151.0));
        assert_eq!(e.mouse_release(MouseButton::Left), None);
        assert_eq!(e.drag_location(), Location::None);
        assert_eq!(e.magnifier_location(), Location::FOLLOW_MOUSE);

        // Release-to-capture setting accepts on release.
        e.set_rect(RectF::default());
        let mut settings = e.settings();
        settings.use_release_to_capture = true;
        e.set_settings(settings);
        e.mouse_press(PointF::new(100.0, 100.0), MouseButton::Left, false);
        e.mouse_move(PointF::new(300.0, 250.0));
        assert_eq!(
            e.mouse_release(MouseButton::Left),
            Some(RectF::new(100.0, 100.0, 201.0, 151.0))
        );
        assert_eq!(e.drag_location(), Location::None);

        // forceReleaseCapture overrides the setting.
        e.set_rect(RectF::default());
        settings.use_release_to_capture = false;
        e.set_settings(settings);
        e.set_force_release_capture(true);
        e.mouse_press(PointF::new(10.0, 10.0), MouseButton::Left, false);
        e.mouse_move(PointF::new(60.0, 70.0));
        assert_eq!(
            e.mouse_release(MouseButton::Left),
            Some(RectF::new(10.0, 10.0, 51.0, 61.0))
        );
    }

    #[test]
    fn mouse_drag_inside_moves_selection_bounded_to_screens() {
        let mut e = default_engine();
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(150.0, 150.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Inside);
        assert_eq!(e.cursor(), CursorShape::ClosedHand);
        e.mouse_move(PointF::new(900.0, 700.0));
        assert_eq!(e.rect(), RectF::new(800.0, 650.0, 200.0, 150.0));
        e.mouse_move(PointF::new(-100.0, -100.0));
        assert_eq!(e.rect(), RectF::new(0.0, 0.0, 200.0, 150.0));
        e.mouse_release(MouseButton::Left);
        assert_eq!(e.drag_location(), Location::None);
        assert_eq!(e.cursor(), CursorShape::OpenHand);
    }

    #[test]
    fn resize_corner_uses_opposite_corner_and_hit_testing() {
        let mut e = default_engine();
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(300.0, 250.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::BottomRight);
        e.mouse_move(PointF::new(400.0, 350.0));
        assert_eq!(e.rect(), RectF::new(100.0, 100.0, 301.0, 251.0));
        e.mouse_release(MouseButton::Left);

        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(100.0, 100.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::TopLeft);
        e.mouse_move(PointF::new(150.0, 150.0));
        assert_eq!(e.rect(), RectF::new(150.0, 150.0, 150.0, 100.0));
        e.mouse_release(MouseButton::Left);

        // Edge handles keep the opposite axis fixed (Top/Bottom/Left/Right).
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(250.0, 101.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Top);
        e.mouse_move(PointF::new(250.0, 60.0));
        assert_eq!(e.rect(), RectF::new(100.0, 59.0, 200.0, 191.0));
        e.mouse_release(MouseButton::Left);

        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(250.0, 249.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Bottom);
        e.mouse_move(PointF::new(250.0, 320.0));
        assert_eq!(e.rect(), RectF::new(100.0, 100.0, 200.0, 222.0));
        e.mouse_release(MouseButton::Left);

        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(299.0, 180.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Right);
        e.mouse_move(PointF::new(350.0, 180.0));
        assert_eq!(e.rect(), RectF::new(100.0, 100.0, 252.0, 150.0));
        e.mouse_release(MouseButton::Left);

        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(101.0, 180.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Left);
        e.mouse_move(PointF::new(50.0, 180.0));
        assert_eq!(e.rect(), RectF::new(49.0, 100.0, 251.0, 150.0));
        e.mouse_release(MouseButton::Left);

        // Hit testing: handles, border strips (only when >= 100x100), inside, outside.
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        assert_eq!(
            e.mouse_location(PointF::new(300.0, 250.0)),
            Location::BottomRight
        );
        assert_eq!(e.mouse_location(PointF::new(250.0, 101.0)), Location::Top);
        assert_eq!(
            e.mouse_location(PointF::new(250.0, 249.0)),
            Location::Bottom
        );
        assert_eq!(e.mouse_location(PointF::new(101.0, 180.0)), Location::Left);
        assert_eq!(e.mouse_location(PointF::new(299.0, 180.0)), Location::Right);
        assert_eq!(
            e.mouse_location(PointF::new(200.0, 175.0)),
            Location::Inside
        );
        assert_eq!(e.mouse_location(PointF::new(50.0, 50.0)), Location::Outside);
        // Small selection has no border-strip resizing.
        e.set_rect_xywh(100.0, 100.0, 80.0, 80.0);
        assert_eq!(
            e.mouse_location(PointF::new(130.0, 130.0)),
            Location::Inside
        );
        // Empty selection is always Outside.
        e.set_rect(RectF::default());
        assert_eq!(
            e.mouse_location(PointF::new(140.0, 101.0)),
            Location::Outside
        );
    }

    #[test]
    fn arrow_keys_move_resize_combine_and_accept() {
        let mut e = engine_with(SelectionSettings::default());
        e.configure_screens(RectF::new(0.0, 0.0, 1000.0, 800.0), 2.0);
        assert_eq!(e.device_pixel_ratio(), 2.0);
        assert_eq!(e.device_pixel(), 0.5);
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);

        // Left moves by dprRound(15, 2) = 15.
        assert_eq!(e.key_press(Key::Left, mods(false, false)), None);
        assert_eq!(e.rect(), RectF::new(85.0, 100.0, 200.0, 150.0));
        assert_eq!(e.magnifier_location(), Location::Left);
        assert!(!e.show_magnifier());
        e.key_release(Key::Left);

        // Shift+Left uses devicePixel = 0.5 and enables the magnifier.
        e.key_press(Key::Left, mods(true, false));
        assert_eq!(e.rect(), RectF::new(84.5, 100.0, 200.0, 150.0));
        assert!(e.show_magnifier());
        e.key_release(Key::Left);
        e.key_release(Key::Shift);
        assert!(!e.show_magnifier());

        // Alt+Right modifies the size (right edge + step 15 => width 215).
        e.key_press(Key::Right, mods(false, true));
        assert_eq!(e.rect(), RectF::new(84.5, 100.0, 215.0, 150.0));
        // modifySize forces the magnifier to BottomRight in the C++.
        assert_eq!(e.magnifier_location(), Location::BottomRight);
        e.key_release(Key::Right);

        e.key_press(Key::Up, mods(false, false));
        assert_eq!(e.rect(), RectF::new(84.5, 85.0, 215.0, 150.0));
        e.key_release(Key::Up);
        e.key_press(Key::Down, mods(false, false));
        assert_eq!(e.rect(), RectF::new(84.5, 100.0, 215.0, 150.0));
        e.key_release(Key::Down);

        // Combining held keys: Left then Up gives a diagonal move and TopLeft magnifier.
        e.set_rect_xywh(500.0, 400.0, 100.0, 100.0);
        e.key_press(Key::Left, mods(false, false));
        assert_eq!(e.rect(), RectF::new(485.0, 400.0, 100.0, 100.0));
        e.key_press(Key::Up, mods(false, false));
        assert_eq!(e.rect(), RectF::new(470.0, 385.0, 100.0, 100.0));
        assert_eq!(e.magnifier_location(), Location::TopLeft);
        e.key_release(Key::Up);
        e.key_release(Key::Left);

        // Arrow keys are disabled while dragging.
        e.mouse_press(PointF::new(520.0, 435.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Inside);
        let before = e.rect();
        e.key_press(Key::Left, mods(false, false));
        assert_eq!(e.rect(), before);
        e.key_release(Key::Left);
        e.mouse_release(MouseButton::Left);

        // Return accepts the normalized selection.
        e.set_rect_xywh(470.0, 385.0, 100.0, 100.0);
        assert_eq!(
            e.key_press(Key::Return, mods(false, false)),
            Some(RectF::new(470.0, 385.0, 100.0, 100.0))
        );
        e.key_release(Key::Return);
        assert_eq!(
            e.key_press(Key::Enter, mods(false, false)),
            Some(RectF::new(470.0, 385.0, 100.0, 100.0))
        );
        e.key_release(Key::Enter);

        // rectAdjustedVisually on a negative-sized rect (matches Geometry.cpp).
        let adjusted =
            rect_adjusted_visually(RectF::new(10.0, 10.0, -5.0, 10.0), 0.0, 0.0, -1.0, 0.0);
        // Negative width swaps xp1/xp2 (left edge moves by -1, right edge stays at 5).
        assert_eq!(adjusted, RectF::new(9.0, 10.0, -4.0, 10.0));
        // Axes alias sanity.
        assert!(Axes::BOTH.contains(Axes::HORIZONTAL));
    }

    #[test]
    fn double_click_right_click_and_clearing() {
        let mut e = default_engine();
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.hover_move(PointF::new(150.0, 150.0));
        assert_eq!(
            e.mouse_double_click(MouseButton::Left),
            Some(RectF::new(100.0, 100.0, 200.0, 150.0))
        );
        e.hover_move(PointF::new(10.0, 10.0));
        assert_eq!(e.mouse_double_click(MouseButton::Left), None);
        assert_eq!(e.mouse_double_click(MouseButton::Right), None);

        // Empty selection: double click accepts the whole screensRect.
        e.set_rect(RectF::default());
        e.hover_move(PointF::new(10.0, 10.0));
        assert_eq!(
            e.mouse_double_click(MouseButton::Left),
            Some(RectF::new(0.0, 0.0, 1000.0, 800.0))
        );

        // Right click clears the selection and starts an Outside drag.
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.mouse_press(PointF::new(200.0, 175.0), MouseButton::Right, false);
        assert!(e.is_empty());
        assert_eq!(e.drag_location(), Location::Outside);
        assert_eq!(e.magnifier_location(), Location::FOLLOW_MOUSE);
        assert_eq!(e.mouse_release(MouseButton::Right), None);
        assert_eq!(e.drag_location(), Location::None);
    }

    #[test]
    fn magnifier_visibility_rules_match_settings() {
        // Always: visible initially (FollowMouse is a valid location).
        let mut always = SelectionEngine::new(SelectionSettings {
            show_magnifier: ShowMagnifierMode::Always,
            ..SelectionSettings::default()
        });
        always.configure_screens(RectF::new(0.0, 0.0, 1000.0, 800.0), 1.0);
        assert!(always.show_magnifier());
        always.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        always.mouse_press(PointF::new(150.0, 150.0), MouseButton::Left, false);
        // Inside is not a valid magnifier location.
        assert_eq!(always.magnifier_location(), Location::Inside);
        assert!(!always.show_magnifier());
        always.mouse_release(MouseButton::Left);
        assert_eq!(always.magnifier_location(), Location::FOLLOW_MOUSE);
        assert!(always.show_magnifier());

        // Never: never visible, even on Shift.
        let mut never = SelectionEngine::new(SelectionSettings {
            show_magnifier: ShowMagnifierMode::Never,
            ..SelectionSettings::default()
        });
        never.configure_screens(RectF::new(0.0, 0.0, 1000.0, 800.0), 1.0);
        assert!(!never.show_magnifier());
        never.key_press(Key::Shift, mods(true, false));
        assert!(!never.show_magnifier());
        never.key_release(Key::Shift);

        // ShiftHeld: Shift shows it while a valid magnifier location is active.
        let mut shift = default_engine();
        assert!(!shift.show_magnifier());
        shift.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        shift.key_press(Key::Shift, mods(true, false));
        assert!(shift.show_magnifier());
        shift.key_release(Key::Shift);
        assert!(!shift.show_magnifier());
        shift.key_press(Key::Left, mods(true, false));
        assert_eq!(shift.magnifier_location(), Location::Left);
        assert!(shift.show_magnifier());
        shift.key_release(Key::Left);
        shift.key_release(Key::Shift);
        assert!(!shift.show_magnifier());
        shift.key_press(Key::Right, mods(false, false));
        assert!(!shift.show_magnifier());
    }

    #[test]
    fn accept_selection_remembers_aligned_rect_when_always() {
        let settings = SelectionSettings {
            remember_selection_rect: RememberSelectionRect::Always,
            ..SelectionSettings::default()
        };
        let mut e = engine_with(settings);
        e.set_rect_xywh(10.4, 20.6, 30.2, 40.1);
        let accepted = e.accept_selection().unwrap();
        assert_eq!((accepted.x, accepted.y), (10.4, 20.6));
        assert!((accepted.width - 30.2).abs() < 1e-9);
        assert!((accepted.height - 40.1).abs() < 1e-9);
        assert_eq!(
            e.take_remembered_rect(),
            Some(RectF::new(10.0, 20.0, 31.0, 41.0))
        );
        assert_eq!(e.take_remembered_rect(), None);

        // Empty selection accepts the whole screensRect.
        e.set_rect(RectF::default());
        assert_eq!(
            e.accept_selection(),
            Some(RectF::new(0.0, 0.0, 1000.0, 800.0))
        );
        assert_eq!(
            e.take_remembered_rect(),
            Some(RectF::new(0.0, 0.0, 0.0, 0.0))
        );

        // Without screens there is no accepted selection.
        let mut empty = SelectionEngine::default();
        assert_eq!(empty.accept_selection(), None);
    }

    #[test]
    fn reset_applies_remember_selection_rules() {
        let mut e = default_engine();
        let remembered = RectF::new(50.0, 50.0, 300.0, 200.0);

        let mut settings = e.settings();
        settings.remember_selection_rect = RememberSelectionRect::Never;
        e.set_settings(settings);
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.reset(remembered);
        assert_eq!(e.rect(), RectF::default());

        settings.remember_selection_rect = RememberSelectionRect::Always;
        e.set_settings(settings);
        e.reset(remembered);
        assert_eq!(e.rect(), remembered);
        // Negative stored dimensions become zero instead of a normalized rect.
        e.reset(RectF::new(-10.0, 20.0, -100.0, 50.0));
        assert_eq!(e.rect(), RectF::default());
        // Remembered rect is clipped to the screens rect.
        e.reset(RectF::new(950.0, 750.0, 100.0, 100.0));
        assert_eq!(e.rect(), RectF::new(950.0, 750.0, 50.0, 50.0));

        settings.remember_selection_rect = RememberSelectionRect::UntilClosed;
        e.set_settings(settings);
        e.set_rect_xywh(100.0, 100.0, 200.0, 150.0);
        e.reset(remembered);
        assert_eq!(e.rect(), RectF::new(100.0, 100.0, 200.0, 150.0));

        // Invalid DPR falls back to 1; valid DPR updates devicePixel.
        e.configure_screens(RectF::new(0.0, 0.0, 1000.0, 800.0), 0.0);
        assert_eq!((e.device_pixel_ratio(), e.device_pixel()), (1.0, 1.0));
        e.configure_screens(RectF::new(0.0, 0.0, 1000.0, 800.0), 2.0);
        assert_eq!((e.device_pixel_ratio(), e.device_pixel()), (2.0, 0.5));
    }

    #[test]
    fn touch_press_uses_larger_handle_radius() {
        let mut e = default_engine();
        e.set_rect_xywh(100.0, 100.0, 200.0, 200.0);
        // 10px right of the bottom-right handle center: outside a 9px mouse handle.
        e.mouse_press(PointF::new(310.0, 300.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Outside);
        e.mouse_release(MouseButton::Left);

        e.mouse_press(PointF::new(310.0, 300.0), MouseButton::Left, true);
        assert_eq!(e.drag_location(), Location::BottomRight);
        e.mouse_release(MouseButton::Left);
        // Releasing restores the mouse radius on the next non-synthesized press.
        e.mouse_press(PointF::new(310.0, 300.0), MouseButton::Left, false);
        assert_eq!(e.drag_location(), Location::Outside);
        e.mouse_release(MouseButton::Left);
    }

    #[test]
    fn hover_cursor_matches_location() {
        let mut e = default_engine();
        e.hover_move(PointF::new(10.0, 10.0));
        assert_eq!(e.cursor(), CursorShape::Cross);
        e.set_rect_xywh(100.0, 100.0, 200.0, 200.0);
        for (pos, cursor) in [
            (PointF::new(150.0, 150.0), CursorShape::OpenHand),
            (PointF::new(100.0, 100.0), CursorShape::SizeFDiag),
            (PointF::new(300.0, 300.0), CursorShape::SizeFDiag),
            (PointF::new(300.0, 100.0), CursorShape::SizeBDiag),
            (PointF::new(100.0, 300.0), CursorShape::SizeBDiag),
            (PointF::new(200.0, 100.0), CursorShape::SizeVer),
            (PointF::new(200.0, 300.0), CursorShape::SizeVer),
            (PointF::new(100.0, 200.0), CursorShape::SizeHor),
            (PointF::new(300.0, 200.0), CursorShape::SizeHor),
            (PointF::new(500.0, 500.0), CursorShape::Cross),
        ] {
            e.hover_move(pos);
            assert_eq!(e.cursor(), cursor, "pos {pos:?}");
        }
        e.mouse_press(PointF::new(150.0, 150.0), MouseButton::Left, false);
        assert_eq!(e.cursor(), CursorShape::ClosedHand);
        e.mouse_release(MouseButton::Left);
        assert_eq!(e.cursor(), CursorShape::OpenHand);
    }
}
