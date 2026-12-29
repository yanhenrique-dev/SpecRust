//! Seletor visual de região (estilo Spectacle): overlay em tela cheia com a
//! captura congelada, máscara ao redor da seleção, alças de redimensionamento,
//! arraste para criar/mover/redimensionar, Enter/duplo clique para confirmar e
//! Esc/botão direito para cancelar.
//!
//! A geometria da seleção é mantida em pixels do quadro completo (o mesmo
//! espaço de `CaptureFrame::rgba`), independente do DPR e do número de saídas.

#![allow(clippy::too_many_arguments)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, BorderStyle, Bounds, ClickEvent, Context, CursorStyle, DisplayId, Entity,
    FocusHandle, ImageSource, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, PathBuilder, Pixels, PlatformDisplay,
    Point, Render, RenderImage, Styled, StyledImage, Window, WindowBounds, WindowDecorations,
    WindowKind, WindowOptions, canvas, div, img, point, prelude::*, px, quad, rgb, rgba, size,
};
use uuid::Uuid;

use crate::annotate;
use crate::capture::{CaptureFrame, ScreenInfo};

/// Retângulo em pixels do quadro completo (coordenadas absolutas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl FrameRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn center(self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn contains_point(self, point: (f64, f64)) -> bool {
        point.0 >= self.x
            && point.0 <= self.right()
            && point.1 >= self.y
            && point.1 <= self.bottom()
    }

    pub fn contains_rect(self, rect: Self) -> bool {
        rect.x >= self.x
            && rect.y >= self.y
            && rect.right() <= self.right()
            && rect.bottom() <= self.bottom()
    }

    pub fn normalized(x0: f64, y0: f64, x1: f64, y1: f64) -> Option<Self> {
        let x = x0.min(x1);
        let y = y0.min(y1);
        let width = (x1 - x0).abs();
        let height = (y1 - y0).abs();
        (width > 0.0 && height > 0.0).then_some(Self::new(x, y, width, height))
    }

    pub fn clamped(self, bounds: Self) -> Option<Self> {
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        let left = self.x.max(bounds.x);
        let top = self.y.max(bounds.y);
        let right = self.right().min(bounds.right());
        let bottom = self.bottom().min(bounds.bottom());
        if right <= left || bottom <= top {
            return None;
        }
        Some(Self::new(left, top, right - left, bottom - top))
    }

    pub fn pixel_crop(self, frame_width: u32, frame_height: u32) -> Option<(u32, u32, u32, u32)> {
        let x0 = self.x.round().clamp(0.0, frame_width as f64) as u32;
        let y0 = self.y.round().clamp(0.0, frame_height as f64) as u32;
        let x1 = self.right().round().clamp(0.0, frame_width as f64) as u32;
        let y1 = self.bottom().round().clamp(0.0, frame_height as f64) as u32;
        (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    const ALL: [(Handle, (f64, f64)); 8] = [
        (Handle::TopLeft, (0.0, 0.0)),
        (Handle::Top, (0.5, 0.0)),
        (Handle::TopRight, (1.0, 0.0)),
        (Handle::Right, (1.0, 0.5)),
        (Handle::BottomRight, (1.0, 1.0)),
        (Handle::Bottom, (0.5, 1.0)),
        (Handle::BottomLeft, (0.0, 1.0)),
        (Handle::Left, (0.0, 0.5)),
    ];

    pub fn position(self, rect: FrameRect) -> (f64, f64) {
        let (fx, fy) = Self::ALL
            .iter()
            .find_map(|(handle, position)| (*handle == self).then_some(*position))
            .unwrap_or((0.0, 0.0));
        (rect.x + rect.width * fx, rect.y + rect.height * fy)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorHint {
    Crosshair,
    ResizeHorizontal,
    ResizeVertical,
    ResizeNwSe,
    ResizeNeSw,
    OpenHand,
    ClosedHand,
}

impl CursorHint {
    pub fn gpui(self) -> CursorStyle {
        match self {
            CursorHint::Crosshair => CursorStyle::Crosshair,
            CursorHint::ResizeHorizontal => CursorStyle::ResizeLeftRight,
            CursorHint::ResizeVertical => CursorStyle::ResizeUpDown,
            CursorHint::ResizeNwSe => CursorStyle::ResizeUpLeftDownRight,
            CursorHint::ResizeNeSw => CursorStyle::ResizeUpRightDownLeft,
            CursorHint::OpenHand => CursorStyle::OpenHand,
            CursorHint::ClosedHand => CursorStyle::ClosedHand,
        }
    }
}

impl Handle {
    fn cursor(self) -> CursorHint {
        match self {
            Handle::TopLeft | Handle::BottomRight => CursorHint::ResizeNwSe,
            Handle::TopRight | Handle::BottomLeft => CursorHint::ResizeNeSw,
            Handle::Top | Handle::Bottom => CursorHint::ResizeVertical,
            Handle::Left | Handle::Right => CursorHint::ResizeHorizontal,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum DragKind {
    Create {
        anchor: (f64, f64),
        previous: Option<FrameRect>,
        active: bool,
    },
    Move {
        start_pointer: (f64, f64),
        start_rect: FrameRect,
    },
    Resize {
        handle: Handle,
        start_pointer: (f64, f64),
        start_rect: FrameRect,
    },
}

/// Máquina de estados pura da seleção, testável sem GPUI.
#[derive(Debug, Clone)]
pub struct SelectionState {
    selection: Option<FrameRect>,
    drag: Option<DragKind>,
    hover: CursorHint,
}

impl SelectionState {
    pub fn new(initial: Option<FrameRect>) -> Self {
        Self {
            selection: initial,
            drag: None,
            hover: CursorHint::Crosshair,
        }
    }

    pub fn selection(&self) -> Option<FrameRect> {
        self.selection
    }

    pub fn set_selection(&mut self, selection: Option<FrameRect>) {
        self.selection = selection;
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn dragging_create(&self) -> bool {
        matches!(self.drag, Some(DragKind::Create { active: true, .. }))
    }

    pub fn cursor(&self) -> CursorHint {
        match self.drag {
            Some(DragKind::Move { .. }) => CursorHint::ClosedHand,
            Some(DragKind::Resize { handle, .. }) => handle.cursor(),
            Some(DragKind::Create { .. }) => CursorHint::Crosshair,
            None => self.hover,
        }
    }

    fn hit_handle(rect: FrameRect, point: (f64, f64), tolerance: f64) -> Option<Handle> {
        let mut best: Option<(f64, Handle)> = None;
        for (handle, _) in Handle::ALL {
            let (hx, hy) = handle.position(rect);
            let dx = point.0 - hx;
            let dy = point.1 - hy;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= tolerance
                && best.is_none_or(|(best_distance, _)| distance < best_distance)
            {
                best = Some((distance, handle));
            }
        }
        best.map(|(_, handle)| handle)
    }

    pub fn update_hover(&mut self, point: (f64, f64), tolerance: f64) {
        self.hover = if self.drag.is_some() {
            self.cursor()
        } else if let Some(rect) = self.selection {
            if let Some(handle) = Self::hit_handle(rect, point, tolerance) {
                handle.cursor()
            } else if rect.contains_point(point) {
                CursorHint::OpenHand
            } else {
                CursorHint::Crosshair
            }
        } else {
            CursorHint::Crosshair
        };
    }

    /// Processa pressionar do botão esquerdo. Retorna `true` quando o
    /// duplo-clique confirma a seleção existente.
    pub fn on_mouse_down(
        &mut self,
        point: (f64, f64),
        bounds: FrameRect,
        tolerance: f64,
        double_click: bool,
    ) -> bool {
        let point = clamp_point(point, bounds);
        if double_click && self.selection.is_some() {
            return true;
        }
        if let Some(rect) = self.selection {
            if let Some(handle) = Self::hit_handle(rect, point, tolerance) {
                self.drag = Some(DragKind::Resize {
                    handle,
                    start_pointer: point,
                    start_rect: rect,
                });
                return false;
            }
            if rect.contains_point(point) {
                self.drag = Some(DragKind::Move {
                    start_pointer: point,
                    start_rect: rect,
                });
                return false;
            }
        }
        self.drag = Some(DragKind::Create {
            anchor: point,
            previous: self.selection,
            active: false,
        });
        false
    }

    /// Processa movimento do mouse. Retorna `true` se a seleção mudou.
    pub fn on_mouse_move(&mut self, point: (f64, f64), bounds: FrameRect, tolerance: f64) -> bool {
        let point = clamp_point(point, bounds);
        let mut changed = false;
        match self.drag {
            Some(DragKind::Create {
                anchor,
                previous,
                active,
            }) => {
                let dx = point.0 - anchor.0;
                let dy = point.1 - anchor.1;
                if !active && dx * dx + dy * dy >= 4.0 {
                    if let Some(rect) = FrameRect::normalized(anchor.0, anchor.1, point.0, point.1)
                        .and_then(|rect| rect.clamped(bounds))
                    {
                        self.selection = Some(rect);
                        self.drag = Some(DragKind::Create {
                            anchor,
                            previous,
                            active: true,
                        });
                        changed = true;
                    }
                } else if active
                    && let Some(rect) = FrameRect::normalized(anchor.0, anchor.1, point.0, point.1)
                        .and_then(|rect| rect.clamped(bounds))
                    && self.selection != Some(rect)
                {
                    self.selection = Some(rect);
                    changed = true;
                }
            }
            Some(DragKind::Move {
                start_pointer,
                start_rect,
            }) => {
                let dx = point.0 - start_pointer.0;
                let dy = point.1 - start_pointer.1;
                let x = (start_rect.x + dx)
                    .clamp(bounds.x, (bounds.right() - start_rect.width).max(bounds.x));
                let y = (start_rect.y + dy).clamp(
                    bounds.y,
                    (bounds.bottom() - start_rect.height).max(bounds.y),
                );
                let rect = FrameRect::new(x, y, start_rect.width, start_rect.height);
                if self.selection != Some(rect) {
                    self.selection = Some(rect);
                    changed = true;
                }
            }
            Some(DragKind::Resize {
                handle,
                start_pointer,
                start_rect,
            }) => {
                let dx = point.0 - start_pointer.0;
                let dy = point.1 - start_pointer.1;
                let min_size = 1.0;
                let mut left = start_rect.x;
                let mut top = start_rect.y;
                let mut right = start_rect.right();
                let mut bottom = start_rect.bottom();
                match handle {
                    Handle::TopLeft => {
                        left = (start_rect.x + dx).clamp(bounds.x, right - min_size);
                        top = (start_rect.y + dy).clamp(bounds.y, bottom - min_size);
                    }
                    Handle::Top => {
                        top = (start_rect.y + dy).clamp(bounds.y, bottom - min_size);
                    }
                    Handle::TopRight => {
                        right = (start_rect.right() + dx).clamp(left + min_size, bounds.right());
                        top = (start_rect.y + dy).clamp(bounds.y, bottom - min_size);
                    }
                    Handle::Right => {
                        right = (start_rect.right() + dx).clamp(left + min_size, bounds.right());
                    }
                    Handle::BottomRight => {
                        right = (start_rect.right() + dx).clamp(left + min_size, bounds.right());
                        bottom = (start_rect.bottom() + dy).clamp(top + min_size, bounds.bottom());
                    }
                    Handle::Bottom => {
                        bottom = (start_rect.bottom() + dy).clamp(top + min_size, bounds.bottom());
                    }
                    Handle::BottomLeft => {
                        left = (start_rect.x + dx).clamp(bounds.x, right - min_size);
                        bottom = (start_rect.bottom() + dy).clamp(top + min_size, bounds.bottom());
                    }
                    Handle::Left => {
                        left = (start_rect.x + dx).clamp(bounds.x, right - min_size);
                    }
                }
                let rect = FrameRect::new(
                    left,
                    top,
                    (right - left).max(min_size),
                    (bottom - top).max(min_size),
                );
                if self.selection != Some(rect) {
                    self.selection = Some(rect);
                    changed = true;
                }
            }
            None => {
                self.update_hover(point, tolerance);
            }
        }
        changed
    }

    /// Processa soltar do botão esquerdo. Retorna `Some(rect)` quando a
    /// seleção deve ser confirmada imediatamente (release-to-capture em uma
    /// criação nova).
    pub fn on_mouse_up(
        &mut self,
        point: (f64, f64),
        bounds: FrameRect,
        release_to_capture: bool,
    ) -> Option<FrameRect> {
        let point = clamp_point(point, bounds);
        let drag = self.drag.take();
        let confirm = match drag {
            Some(DragKind::Create {
                anchor,
                previous,
                active,
            }) => {
                if active {
                    if let Some(rect) = FrameRect::normalized(anchor.0, anchor.1, point.0, point.1)
                        .and_then(|rect| rect.clamped(bounds))
                    {
                        self.selection = Some(rect);
                    }
                    release_to_capture.then_some(self.selection).flatten()
                } else {
                    self.selection = previous;
                    None
                }
            }
            _ => None,
        };
        self.update_hover(point, 8.0);
        confirm
    }

    pub fn cancel_drag(&mut self) {
        if let Some(DragKind::Create { previous, .. }) = self.drag.take() {
            self.selection = previous;
        } else {
            self.drag = None;
        }
    }

    pub fn move_by(&mut self, dx: f64, dy: f64, bounds: FrameRect) -> bool {
        let Some(rect) = self.selection else {
            return false;
        };
        let x = (rect.x + dx).clamp(bounds.x, (bounds.right() - rect.width).max(bounds.x));
        let y = (rect.y + dy).clamp(bounds.y, (bounds.bottom() - rect.height).max(bounds.y));
        let moved = FrameRect::new(x, y, rect.width, rect.height);
        self.selection = Some(moved);
        moved != rect
    }

    pub fn resize_by(&mut self, dw: f64, dh: f64, bounds: FrameRect) -> bool {
        let Some(rect) = self.selection else {
            return false;
        };
        let width = (rect.width + dw).clamp(1.0, (bounds.right() - rect.x).max(1.0));
        let height = (rect.height + dh).clamp(1.0, (bounds.bottom() - rect.y).max(1.0));
        let resized = FrameRect::new(rect.x, rect.y, width, height);
        self.selection = Some(resized);
        resized != rect
    }
}

fn clamp_point(point: (f64, f64), bounds: FrameRect) -> (f64, f64) {
    (
        point.0.clamp(bounds.x, bounds.right()),
        point.1.clamp(bounds.y, bounds.bottom()),
    )
}

/// Ação escolhida na barra finalizadora do overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionFinalizeAction {
    OpenEditor,
    Save,
    Copy,
    Record,
}

/// Resultado da seleção de região entregue ao app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RegionOutcome {
    Selected(FrameRect),
    Finalize(FrameRect, RegionFinalizeAction),
    Cancelled,
}

/// Ferramentas da barra de anotações do overlay (estilo Spectacle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverlayTool {
    None,
    Freehand,
    Highlighter,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Pixelate,
    Blur,
    Text,
    Number,
}

/// Conjunto de opções exibido na barra contextual (estilo Spectacle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ToolOptions {
    #[default]
    None,
    Stroke,
    Text,
    Effect,
    Number,
}

/// Ícones vetoriais desenhados em Rust puro (estilo Breeze), sem tema externo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverlayIcon {
    Undo,
    Redo,
    Crop,
    Freehand,
    Highlighter,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Pixelate,
    Blur,
    Text,
    Number,
    Accept,
    Cancel,
    Save,
    Copy,
    Record,
    Minus,
    Plus,
    Camera,
    Monitor,
    Window,
    Settings,
    Move,
    Ocr,
    Folder,
    Share,
}

impl OverlayTool {
    const ALL: [Self; 11] = [
        Self::None,
        Self::Freehand,
        Self::Highlighter,
        Self::Line,
        Self::Arrow,
        Self::Rectangle,
        Self::Ellipse,
        Self::Pixelate,
        Self::Blur,
        Self::Text,
        Self::Number,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::None => "region-tool-none",
            Self::Freehand => "region-tool-freehand",
            Self::Highlighter => "region-tool-highlighter",
            Self::Line => "region-tool-line",
            Self::Arrow => "region-tool-arrow",
            Self::Rectangle => "region-tool-rectangle",
            Self::Ellipse => "region-tool-ellipse",
            Self::Pixelate => "region-tool-pixelate",
            Self::Blur => "region-tool-blur",
            Self::Text => "region-tool-text",
            Self::Number => "region-tool-number",
        }
    }

    fn icon(self) -> OverlayIcon {
        match self {
            Self::None => OverlayIcon::Crop,
            Self::Freehand => OverlayIcon::Freehand,
            Self::Highlighter => OverlayIcon::Highlighter,
            Self::Line => OverlayIcon::Line,
            Self::Arrow => OverlayIcon::Arrow,
            Self::Rectangle => OverlayIcon::Rectangle,
            Self::Ellipse => OverlayIcon::Ellipse,
            Self::Pixelate => OverlayIcon::Pixelate,
            Self::Blur => OverlayIcon::Blur,
            Self::Text => OverlayIcon::Text,
            Self::Number => OverlayIcon::Number,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::None => "Selecionar região",
            Self::Freehand => "Mão livre",
            Self::Highlighter => "Marca-texto",
            Self::Line => "Linha",
            Self::Arrow => "Seta",
            Self::Rectangle => "Retângulo",
            Self::Ellipse => "Elipse",
            Self::Pixelate => "Pixelado",
            Self::Blur => "Desfoque",
            Self::Text => "Texto",
            Self::Number => "Número",
        }
    }

    fn options_kind(self) -> ToolOptions {
        match self {
            Self::None => ToolOptions::None,
            Self::Freehand
            | Self::Highlighter
            | Self::Line
            | Self::Arrow
            | Self::Rectangle
            | Self::Ellipse => ToolOptions::Stroke,
            Self::Text => ToolOptions::Text,
            Self::Pixelate | Self::Blur => ToolOptions::Effect,
            Self::Number => ToolOptions::Number,
        }
    }

    fn shape(self) -> Option<annotate::ShapeTool> {
        Some(match self {
            Self::Line => annotate::ShapeTool::Line,
            Self::Arrow => annotate::ShapeTool::Arrow,
            Self::Rectangle => annotate::ShapeTool::Rectangle,
            Self::Ellipse => annotate::ShapeTool::Ellipse,
            Self::Pixelate => annotate::ShapeTool::Pixelate,
            Self::Blur => annotate::ShapeTool::Blur,
            Self::None | Self::Freehand | Self::Highlighter | Self::Text | Self::Number => {
                return None;
            }
        })
    }

    fn color_alpha(self) -> u8 {
        if self == Self::Highlighter { 120 } else { 255 }
    }

    fn stroke_scale(self) -> f64 {
        if self == Self::Highlighter { 4.0 } else { 1.0 }
    }
}

pub(crate) const TOOL_COLORS: [u32; 5] = [0xff3b30, 0xffffff, 0xffeb3b, 0x34c759, 0x0a84ff];
pub(crate) const TOOL_COLOR_NAMES: [&str; 5] = ["Vermelho", "Branco", "Amarelo", "Verde", "Azul"];
pub(crate) const STROKE_WIDTH_MIN: u32 = 1;
pub(crate) const STROKE_WIDTH_MAX: u32 = 32;
pub(crate) const STROKE_WIDTH_DEFAULT: u32 = 4;
pub(crate) const STRENGTH_MIN: u32 = 1;
pub(crate) const STRENGTH_MAX: u32 = 10;
pub(crate) const STRENGTH_DEFAULT: u32 = 5;
pub(crate) const MARKER_MIN: u32 = 1;
pub(crate) const MARKER_MAX: u32 = 999;

pub(crate) fn color_rgba(hex: u32, alpha: u8) -> [u8; 4] {
    [
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
        alpha,
    ]
}

fn color_gpui(rgba_color: [u8; 4]) -> gpui::Rgba {
    rgba(
        (rgba_color[0] as u32) << 24
            | (rgba_color[1] as u32) << 16
            | (rgba_color[2] as u32) << 8
            | rgba_color[3] as u32,
    )
}

pub(crate) fn tool_text_size(stroke_width: f64) -> f32 {
    (annotate::DEFAULT_TEXT_SIZE as f64 * (stroke_width / 4.0)).clamp(14.0, 120.0) as f32
}

#[derive(Debug, Clone)]
struct AnnotationDrag {
    start: (f64, f64),
    current: (f64, f64),
    points: Vec<(f64, f64)>,
}

/// Recorte da seleção usado como canvas de anotação: assim como no Spectacle,
/// o desenho é limitado à área selecionada e nunca vaza para fora da máscara.
struct SelectionCanvas {
    origin_x: u32,
    origin_y: u32,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl SelectionCanvas {
    fn extract(
        annotated: &[u8],
        frame_width: u32,
        frame_height: u32,
        selection: FrameRect,
    ) -> Option<Self> {
        if frame_width == 0
            || frame_height == 0
            || annotated.len() < (frame_width * frame_height * 4) as usize
        {
            return None;
        }
        let (origin_x, origin_y, width, height) = annotate::crop_rect_bounds(
            frame_width,
            frame_height,
            selection.x,
            selection.y,
            selection.width,
            selection.height,
        )?;
        let row_bytes = (width * 4) as usize;
        let mut pixels = Vec::with_capacity(row_bytes * height as usize);
        for row in origin_y..origin_y + height {
            let start = ((row * frame_width + origin_x) * 4) as usize;
            pixels.extend_from_slice(&annotated[start..start + row_bytes]);
        }
        Some(Self {
            origin_x,
            origin_y,
            width,
            height,
            pixels,
        })
    }

    fn to_local(&self, point: (f64, f64)) -> (f64, f64) {
        (
            point.0 - self.origin_x as f64,
            point.1 - self.origin_y as f64,
        )
    }

    fn paste_into(&self, target: &mut [u8], frame_width: u32, frame_height: u32) -> bool {
        if target.len() < (frame_width * frame_height * 4) as usize {
            return false;
        }
        let row_bytes = (self.width * 4) as usize;
        for row in 0..self.height {
            let dst_row = self.origin_y + row;
            if dst_row >= frame_height || self.origin_x + self.width > frame_width {
                return false;
            }
            let dst_start = ((dst_row * frame_width + self.origin_x) * 4) as usize;
            let src_start = (row * self.width * 4) as usize;
            target[dst_start..dst_start + row_bytes]
                .copy_from_slice(&self.pixels[src_start..src_start + row_bytes]);
        }
        true
    }
}

/// Estado compartilhado entre todas as janelas do overlay de uma captura.
#[derive(Clone)]
pub struct OverlaySession {
    finished: Rc<Cell<bool>>,
    windows: Rc<RefCell<Vec<AnyWindowHandle>>>,
    probe_claimed: Rc<Cell<bool>>,
    selection: Rc<RefCell<Option<FrameRect>>>,
    frame_width: u32,
    frame_height: u32,
    annotated: Rc<RefCell<Vec<u8>>>,
    revision: Rc<Cell<u64>>,
    undo: Rc<RefCell<Vec<Vec<u8>>>>,
    redo: Rc<RefCell<Vec<Vec<u8>>>>,
    next_marker: Rc<Cell<u32>>,
    tool: Rc<RefCell<OverlayTool>>,
    color_index: Rc<Cell<usize>>,
    stroke_width: Rc<Cell<u32>>,
    strength: Rc<Cell<u32>>,
}

impl OverlaySession {
    pub fn new(frame_width: u32, frame_height: u32, rgba: Vec<u8>) -> Self {
        Self {
            finished: Rc::new(Cell::new(false)),
            windows: Rc::new(RefCell::new(Vec::new())),
            probe_claimed: Rc::new(Cell::new(false)),
            selection: Rc::new(RefCell::new(None)),
            frame_width,
            frame_height,
            annotated: Rc::new(RefCell::new(rgba)),
            revision: Rc::new(Cell::new(0)),
            undo: Rc::new(RefCell::new(Vec::new())),
            redo: Rc::new(RefCell::new(Vec::new())),
            next_marker: Rc::new(Cell::new(1)),
            tool: Rc::new(RefCell::new(OverlayTool::None)),
            color_index: Rc::new(Cell::new(0)),
            stroke_width: Rc::new(Cell::new(STROKE_WIDTH_DEFAULT)),
            strength: Rc::new(Cell::new(STRENGTH_DEFAULT)),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.finished.get()
    }

    pub fn mark_finished(&self) {
        self.finished.set(true);
    }

    pub fn selection(&self) -> Option<FrameRect> {
        *self.selection.borrow()
    }

    pub fn set_selection(&self, selection: Option<FrameRect>) {
        *self.selection.borrow_mut() = selection;
    }

    pub fn annotated_rgba(&self) -> Vec<u8> {
        self.annotated.borrow().clone()
    }

    fn crop_annotated(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Option<(Vec<u8>, u32, u32)> {
        let annotated = self.annotated.borrow();
        annotate::crop_rgba(
            &annotated,
            self.frame_width,
            self.frame_height,
            x,
            y,
            width,
            height,
        )
    }

    fn frame_size(&self) -> (u32, u32) {
        (self.frame_width, self.frame_height)
    }

    fn revision(&self) -> u64 {
        self.revision.get()
    }

    fn tool(&self) -> OverlayTool {
        *self.tool.borrow()
    }

    fn set_tool(&self, tool: OverlayTool) {
        *self.tool.borrow_mut() = tool;
    }

    fn color_index(&self) -> usize {
        self.color_index.get().min(TOOL_COLORS.len() - 1)
    }

    fn set_color_index(&self, index: usize) {
        self.color_index.set(index.min(TOOL_COLORS.len() - 1));
    }

    fn color_hex(&self) -> u32 {
        TOOL_COLORS[self.color_index()]
    }

    fn stroke_width_value(&self) -> u32 {
        self.stroke_width
            .get()
            .clamp(STROKE_WIDTH_MIN, STROKE_WIDTH_MAX)
    }

    fn adjust_stroke_width(&self, delta: i32) -> u32 {
        let current = self.stroke_width_value() as i32;
        let next = (current + delta).clamp(STROKE_WIDTH_MIN as i32, STROKE_WIDTH_MAX as i32);
        self.stroke_width.set(next as u32);
        next as u32
    }

    fn stroke_width(&self) -> f64 {
        self.stroke_width_value() as f64
    }

    fn strength_value(&self) -> u32 {
        self.strength.get().clamp(STRENGTH_MIN, STRENGTH_MAX)
    }

    fn adjust_strength(&self, delta: i32) -> u32 {
        let current = self.strength_value() as i32;
        let next = (current + delta).clamp(STRENGTH_MIN as i32, STRENGTH_MAX as i32);
        self.strength.set(next as u32);
        next as u32
    }

    fn blur_radius(&self) -> u32 {
        self.strength_value() + 3
    }

    fn pixelate_block(&self) -> u32 {
        self.strength_value() * 2 + 2
    }

    fn annotation_color(&self) -> [u8; 4] {
        color_rgba(self.color_hex(), self.tool().color_alpha())
    }

    fn annotation_stroke(&self) -> f64 {
        self.stroke_width() * self.tool().stroke_scale()
    }

    fn annotation_text_size(&self) -> f32 {
        tool_text_size(self.stroke_width())
    }

    fn peek_marker(&self) -> u32 {
        self.next_marker.get().clamp(MARKER_MIN, MARKER_MAX)
    }

    fn adjust_marker(&self, delta: i32) -> u32 {
        let current = self.peek_marker() as i32;
        let next = (current + delta).clamp(MARKER_MIN as i32, MARKER_MAX as i32);
        self.next_marker.set(next as u32);
        next as u32
    }

    fn push_undo(&self, before: Vec<u8>, after: Vec<u8>) {
        let mut undo = self.undo.borrow_mut();
        if undo.len() >= 8 {
            undo.remove(0);
        }
        undo.push(before);
        self.redo.borrow_mut().clear();
        *self.annotated.borrow_mut() = after;
        self.revision.set(self.revision.get().saturating_add(1));
    }

    fn undo_annotation(&self) -> bool {
        let previous = self.undo.borrow_mut().pop();
        if let Some(previous) = previous {
            let mut redo = self.redo.borrow_mut();
            if redo.len() >= 8 {
                redo.remove(0);
            }
            redo.push(self.annotated.borrow().clone());
            *self.annotated.borrow_mut() = previous;
            self.revision.set(self.revision.get().saturating_add(1));
            true
        } else {
            false
        }
    }

    fn redo_annotation(&self) -> bool {
        let next = self.redo.borrow_mut().pop();
        if let Some(next) = next {
            let mut undo = self.undo.borrow_mut();
            if undo.len() >= 8 {
                undo.remove(0);
            }
            undo.push(self.annotated.borrow().clone());
            *self.annotated.borrow_mut() = next;
            self.revision.set(self.revision.get().saturating_add(1));
            true
        } else {
            false
        }
    }

    fn can_undo(&self) -> bool {
        !self.undo.borrow().is_empty()
    }

    fn can_redo(&self) -> bool {
        !self.redo.borrow().is_empty()
    }

    fn next_marker(&self) -> u32 {
        let number = self.peek_marker();
        self.next_marker
            .set(number.saturating_add(1).min(MARKER_MAX + 1));
        number
    }

    pub fn register_window(&self, handle: AnyWindowHandle) {
        self.windows.borrow_mut().push(handle);
    }

    fn window_handles(&self) -> Vec<AnyWindowHandle> {
        self.windows.borrow().clone()
    }

    pub fn take_windows(&self) -> Vec<AnyWindowHandle> {
        std::mem::take(&mut *self.windows.borrow_mut())
    }

    fn claim_probe(&self) -> bool {
        !self.probe_claimed.replace(true)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OverlayConfig {
    pub release_to_capture: bool,
    pub light_mask: bool,
    /// Exibe barra de anotações e ações depois que há uma seleção.
    pub editor: bool,
    /// Modo de gravação de região: mostra a barra finalizadora com "Gravar".
    pub record_mode: bool,
}

/// Uma janela de overlay (uma por saída no Wayland; uma única no X11).
#[derive(Clone)]
pub struct OverlaySpec {
    pub display_id: Option<DisplayId>,
    pub display_bounds: Option<Bounds<Pixels>>,
    pub display_name: String,
    /// Região do quadro completo exibida nesta janela (pixels do quadro).
    pub slice: FrameRect,
    pub render: Arc<RenderImage>,
}

/// Calcula o recorte do quadro correspondente a uma saída cadastrada.
pub fn slice_for_screen(frame: &CaptureFrame, screen: &ScreenInfo) -> Option<FrameRect> {
    let scale = if frame.scale > 0.0 { frame.scale } else { 1.0 };
    let x = (screen.raw_x - frame.logical_x) * scale;
    let y = (screen.raw_y - frame.logical_y) * scale;
    let width = screen.width * scale;
    let height = screen.height * scale;
    let (x0, y0, w, h) =
        annotate::crop_rect_bounds(frame.width, frame.height, x, y, width, height)?;
    Some(FrameRect::new(x0 as f64, y0 as f64, w as f64, h as f64))
}

fn make_spec(
    frame: &CaptureFrame,
    display_id: DisplayId,
    display_bounds: Bounds<Pixels>,
    display_name: String,
    slice: FrameRect,
) -> Option<OverlaySpec> {
    let (rgba, width, height) = annotate::crop_rgba(
        &frame.rgba,
        frame.width,
        frame.height,
        slice.x,
        slice.y,
        slice.width,
        slice.height,
    )?;
    let render = crate::app::render_image_from_rgba(width, height, &rgba).ok()?;
    Some(OverlaySpec {
        display_id: Some(display_id),
        display_bounds: Some(display_bounds),
        display_name,
        slice,
        render,
    })
}

/// Calcula os alvos de overlay a partir das saídas e do quadro capturado.
pub fn build_overlay_specs(
    frame: &CaptureFrame,
    displays: &[Rc<dyn PlatformDisplay>],
    screens: &[ScreenInfo],
    is_wayland: bool,
) -> Vec<OverlaySpec> {
    if displays.is_empty() || frame.width == 0 || frame.height == 0 || frame.rgba.is_empty() {
        return Vec::new();
    }
    if !is_wayland {
        let display = &displays[0];
        let slice = FrameRect::new(0.0, 0.0, frame.width as f64, frame.height as f64);
        return make_spec(
            frame,
            display.id(),
            display.bounds(),
            "X11".to_string(),
            slice,
        )
        .into_iter()
        .collect();
    }

    let mut remaining_screens: Vec<usize> = (0..screens.len()).collect();
    let mut assignments: Vec<Option<usize>> = vec![None; displays.len()];
    // 1) UUID v5 (nome da saída), usado pelo backend Wayland do GPUI.
    for (display_index, display) in displays.iter().enumerate() {
        let uuid = display.uuid().ok();
        if let Some(index) = remaining_screens.iter().copied().find(|index| {
            uuid.is_some_and(|uuid| {
                Uuid::new_v5(&Uuid::NAMESPACE_DNS, screens[*index].name.as_bytes()) == uuid
            })
        }) {
            assignments[display_index] = Some(index);
            remaining_screens.retain(|candidate| *candidate != index);
        }
    }
    // 2) Origem lógica (wl_output geometry).
    for (display_index, display) in displays.iter().enumerate() {
        if assignments[display_index].is_some() {
            continue;
        }
        let origin = display.bounds().origin;
        if let Some(index) = remaining_screens.iter().copied().find(|index| {
            let screen = &screens[*index];
            (screen.raw_x - origin.x.as_f32() as f64).abs() < 2.0
                && (screen.raw_y - origin.y.as_f32() as f64).abs() < 2.0
        }) {
            assignments[display_index] = Some(index);
            remaining_screens.retain(|candidate| *candidate != index);
        }
    }
    // 3) Ordem espacial (y, x) para o restante quando as quantidades batem.
    let unassigned_count = assignments
        .iter()
        .filter(|assignment| assignment.is_none())
        .count();
    if remaining_screens.len() == unassigned_count {
        let mut unassigned_displays: Vec<usize> = assignments
            .iter()
            .enumerate()
            .filter_map(|(index, assignment)| assignment.is_none().then_some(index))
            .collect();
        unassigned_displays.sort_by(|a, b| {
            let ba = displays[*a].bounds().origin;
            let bb = displays[*b].bounds().origin;
            (ba.y.as_f32(), ba.x.as_f32())
                .partial_cmp(&(bb.y.as_f32(), bb.x.as_f32()))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        remaining_screens.sort_by(|a, b| {
            let sa = &screens[*a];
            let sb = &screens[*b];
            (sa.raw_y, sa.raw_x)
                .partial_cmp(&(sb.raw_y, sb.raw_x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (display_index, screen_index) in unassigned_displays
            .into_iter()
            .zip(remaining_screens.drain(..))
        {
            assignments[display_index] = Some(screen_index);
        }
    }

    let mut specs = Vec::with_capacity(displays.len());
    for (display_index, display) in displays.iter().enumerate() {
        let slice = assignments[display_index]
            .and_then(|screen_index| slice_for_screen(frame, &screens[screen_index]))
            .unwrap_or_else(|| FrameRect::new(0.0, 0.0, frame.width as f64, frame.height as f64));
        let name = assignments[display_index]
            .map(|index| screens[index].name.clone())
            .unwrap_or_else(|| format!("display-{display_index}"));
        if let Some(spec) = make_spec(frame, display.id(), display.bounds(), name, slice) {
            specs.push(spec);
        }
    }
    specs
}

/// Constrói as `WindowOptions` específicas da plataforma para um overlay.
pub fn overlay_window_options(spec: &OverlaySpec, is_wayland: bool) -> WindowOptions {
    if is_wayland {
        #[cfg(target_os = "linux")]
        let kind = WindowKind::LayerShell(gpui::layer_shell::LayerShellOptions {
            namespace: "specrust-region-selector".to_string(),
            layer: gpui::layer_shell::Layer::Overlay,
            anchor: gpui::layer_shell::Anchor::TOP
                | gpui::layer_shell::Anchor::BOTTOM
                | gpui::layer_shell::Anchor::LEFT
                | gpui::layer_shell::Anchor::RIGHT,
            exclusive_zone: Some(px(-1.0)),
            keyboard_interactivity: gpui::layer_shell::KeyboardInteractivity::OnDemand,
            ..Default::default()
        });
        #[cfg(not(target_os = "linux"))]
        let kind = WindowKind::Normal;
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.0), px(0.0)),
                size(px(0.0), px(0.0)),
            ))),
            display_id: spec.display_id,
            titlebar: None,
            focus: true,
            show: true,
            kind,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: gpui::WindowBackgroundAppearance::Opaque,
            app_id: Some("org.specrust.SpecRust".to_string()),
            window_decorations: Some(WindowDecorations::Server),
            ..Default::default()
        }
    } else {
        let bounds = spec
            .display_bounds
            .unwrap_or_else(|| Bounds::new(point(px(0.0), px(0.0)), size(px(1280.0), px(720.0))));
        // O backend X11 do GPUI cria a janela em `x + 2` e depois corrige
        // apenas quando o canto fica em (0, 0); compensamos esse deslocamento
        // para o overlay começar exatamente na origem da tela.
        let display_width = bounds.size.width.as_f32() as f64;
        let scale = if display_width > 0.0 {
            (spec.slice.width / display_width).max(0.1)
        } else {
            1.0
        };
        let bounds = Bounds::new(
            point(bounds.origin.x - px((2.0 / scale) as f32), bounds.origin.y),
            bounds.size,
        );
        WindowOptions {
            window_bounds: Some(WindowBounds::Fullscreen(bounds)),
            display_id: spec.display_id,
            titlebar: None,
            focus: true,
            show: true,
            kind: WindowKind::Normal,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: gpui::WindowBackgroundAppearance::Opaque,
            app_id: Some("org.specrust.SpecRust".to_string()),
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        }
    }
}

pub(crate) const BREEZE_HIGHLIGHT: u32 = 0x3daee9;
pub(crate) const BREEZE_RECORD: u32 = 0xda4453;
pub(crate) const TOOLTIP_DELAY: Duration = Duration::from_millis(450);

pub(crate) fn breeze_toolbar_bg() -> gpui::Rgba {
    rgba(0x232629f2)
}

pub(crate) fn breeze_toolbar_border() -> gpui::Rgba {
    rgba(0xfcfcfc33)
}

pub(crate) fn breeze_hover_bg() -> gpui::Rgba {
    rgba(0xfcfcfc1a)
}

pub(crate) fn breeze_text() -> gpui::Rgba {
    rgb(0xfcfcfc)
}

pub(crate) fn breeze_muted_text() -> gpui::Rgba {
    rgba(0xfcfcfc99)
}

pub(crate) fn breeze_disabled_text() -> gpui::Rgba {
    rgba(0xfcfcfc59)
}

pub(crate) struct OverlayTooltip {
    pub(crate) text: String,
}

impl Render for OverlayTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(0x1b1e20))
            .border_1()
            .border_color(breeze_toolbar_border())
            .text_xs()
            .text_color(breeze_text())
            .shadow_md()
            .child(self.text.clone())
    }
}

pub(crate) fn paint_icon(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    icon: OverlayIcon,
    color: gpui::Rgba,
) {
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    let size = w.min(h);
    let box_size = size * 0.68;
    let ox = bounds.origin.x.as_f32() + (w - box_size) / 2.0;
    let oy = bounds.origin.y.as_f32() + (h - box_size) / 2.0;
    let k = box_size / 24.0;
    let p = move |x: f32, y: f32| point(px(ox + x * k), px(oy + y * k));
    let sw = px((size * 0.078).clamp(1.25, 2.2));
    let mut pb = PathBuilder::stroke(sw);
    let mut fill_pb: Option<PathBuilder> = None;
    let push_circle = |builder: &mut PathBuilder, cx: f32, cy: f32, r: f32, segments: usize| {
        for index in 0..segments {
            let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
            let pt = p(cx + r * angle.cos(), cy + r * angle.sin());
            if index == 0 {
                builder.move_to(pt);
            } else {
                builder.line_to(pt);
            }
        }
        builder.close();
    };
    match icon {
        OverlayIcon::Undo => {
            pb.move_to(p(8.5, 4.5));
            pb.line_to(p(3.0, 10.0));
            pb.line_to(p(8.5, 15.5));
            pb.move_to(p(3.0, 10.0));
            pb.line_to(p(13.5, 10.0));
            pb.cubic_bezier_to(p(20.5, 17.5), p(17.5, 10.0), p(20.5, 12.5));
        }
        OverlayIcon::Redo => {
            pb.move_to(p(15.5, 4.5));
            pb.line_to(p(21.0, 10.0));
            pb.line_to(p(15.5, 15.5));
            pb.move_to(p(21.0, 10.0));
            pb.line_to(p(10.5, 10.0));
            pb.cubic_bezier_to(p(3.5, 17.5), p(6.5, 10.0), p(3.5, 12.5));
        }
        OverlayIcon::Crop => {
            pb.move_to(p(7.0, 3.0));
            pb.line_to(p(7.0, 17.0));
            pb.line_to(p(21.0, 17.0));
            pb.move_to(p(3.0, 7.0));
            pb.line_to(p(17.0, 7.0));
            pb.line_to(p(17.0, 21.0));
        }
        OverlayIcon::Freehand => {
            for index in 0..=24 {
                let t = index as f32 / 24.0;
                let x = 4.0 + t * 16.0;
                let y = 12.0 - 4.6 * (t * std::f32::consts::TAU).sin();
                if index == 0 {
                    pb.move_to(p(x, y));
                } else {
                    pb.line_to(p(x, y));
                }
            }
        }
        OverlayIcon::Highlighter => {
            let mut fb = PathBuilder::fill();
            fb.add_polygon(&[p(4.5, 20.0), p(6.8, 14.6), p(9.8, 17.6)], true);
            fb.add_polygon(
                &[p(8.2, 12.6), p(15.6, 5.0), p(19.4, 8.6), p(12.0, 16.4)],
                true,
            );
            fill_pb = Some(fb);
        }
        OverlayIcon::Line => {
            pb.move_to(p(5.0, 19.0));
            pb.line_to(p(19.0, 5.0));
        }
        OverlayIcon::Arrow => {
            pb.move_to(p(5.0, 19.0));
            pb.line_to(p(18.5, 5.5));
            pb.move_to(p(11.0, 5.5));
            pb.line_to(p(18.5, 5.5));
            pb.line_to(p(18.5, 13.0));
        }
        OverlayIcon::Rectangle => {
            pb.move_to(p(4.0, 6.0));
            pb.line_to(p(20.0, 6.0));
            pb.line_to(p(20.0, 18.0));
            pb.line_to(p(4.0, 18.0));
            pb.close();
        }
        OverlayIcon::Ellipse => {
            push_circle(&mut pb, 12.0, 12.0, 8.0, 36);
        }
        OverlayIcon::Pixelate => {
            let mut fb = PathBuilder::fill();
            for row in 0..3 {
                for col in 0..3 {
                    if (row + col) % 2 == 0 {
                        let x = 4.0 + col as f32 * 5.3333;
                        let y = 4.0 + row as f32 * 5.3333;
                        fb.add_polygon(
                            &[
                                p(x + 0.35, y + 0.35),
                                p(x + 4.98, y + 0.35),
                                p(x + 4.98, y + 4.98),
                                p(x + 0.35, y + 4.98),
                            ],
                            true,
                        );
                    }
                }
            }
            fill_pb = Some(fb);
            pb.move_to(p(4.0, 4.0));
            pb.line_to(p(20.0, 4.0));
            pb.line_to(p(20.0, 20.0));
            pb.line_to(p(4.0, 20.0));
            pb.close();
        }
        OverlayIcon::Blur => {
            let mut fb = PathBuilder::fill();
            for index in 0..8 {
                let angle = index as f32 / 8.0 * std::f32::consts::TAU;
                push_circle(
                    &mut fb,
                    12.0 + 7.6 * angle.cos(),
                    12.0 + 7.6 * angle.sin(),
                    1.45,
                    10,
                );
            }
            push_circle(&mut fb, 12.0, 12.0, 2.3, 12);
            fill_pb = Some(fb);
        }
        OverlayIcon::Text => {
            pb.move_to(p(5.0, 5.5));
            pb.line_to(p(19.0, 5.5));
            pb.move_to(p(12.0, 5.5));
            pb.line_to(p(12.0, 19.5));
            pb.move_to(p(9.0, 19.5));
            pb.line_to(p(15.0, 19.5));
        }
        OverlayIcon::Number => {
            push_circle(&mut pb, 12.0, 12.0, 8.4, 32);
            pb.move_to(p(12.4, 8.0));
            pb.line_to(p(10.2, 9.8));
            pb.move_to(p(12.4, 8.0));
            pb.line_to(p(12.4, 16.0));
            pb.move_to(p(9.4, 16.0));
            pb.line_to(p(15.4, 16.0));
        }
        OverlayIcon::Accept => {
            pb.move_to(p(4.8, 12.5));
            pb.line_to(p(9.8, 17.5));
            pb.line_to(p(19.4, 6.8));
        }
        OverlayIcon::Cancel => {
            pb.move_to(p(6.0, 6.0));
            pb.line_to(p(18.0, 18.0));
            pb.move_to(p(18.0, 6.0));
            pb.line_to(p(6.0, 18.0));
        }
        OverlayIcon::Save => {
            pb.move_to(p(12.0, 4.0));
            pb.line_to(p(12.0, 15.0));
            pb.move_to(p(8.0, 11.0));
            pb.line_to(p(12.0, 15.0));
            pb.line_to(p(16.0, 11.0));
            pb.move_to(p(4.0, 15.0));
            pb.line_to(p(4.0, 20.0));
            pb.line_to(p(20.0, 20.0));
            pb.line_to(p(20.0, 15.0));
        }
        OverlayIcon::Copy => {
            pb.move_to(p(8.5, 8.5));
            pb.line_to(p(8.5, 4.0));
            pb.line_to(p(20.0, 4.0));
            pb.line_to(p(20.0, 15.5));
            pb.line_to(p(15.5, 15.5));
            pb.move_to(p(4.0, 8.5));
            pb.line_to(p(15.5, 8.5));
            pb.line_to(p(15.5, 20.0));
            pb.line_to(p(4.0, 20.0));
            pb.close();
        }
        OverlayIcon::Record => {
            let mut fb = PathBuilder::fill();
            push_circle(&mut fb, 12.0, 12.0, 6.0, 24);
            fill_pb = Some(fb);
        }
        OverlayIcon::Minus => {
            pb.move_to(p(6.0, 12.0));
            pb.line_to(p(18.0, 12.0));
        }
        OverlayIcon::Plus => {
            pb.move_to(p(6.0, 12.0));
            pb.line_to(p(18.0, 12.0));
            pb.move_to(p(12.0, 6.0));
            pb.line_to(p(12.0, 18.0));
        }
        OverlayIcon::Camera => {
            pb.move_to(p(3.5, 8.0));
            pb.line_to(p(8.0, 8.0));
            pb.line_to(p(9.5, 5.5));
            pb.line_to(p(14.5, 5.5));
            pb.line_to(p(16.0, 8.0));
            pb.line_to(p(20.5, 8.0));
            pb.line_to(p(20.5, 19.0));
            pb.line_to(p(3.5, 19.0));
            pb.close();
            push_circle(&mut pb, 12.0, 13.2, 3.4, 24);
        }
        OverlayIcon::Monitor => {
            pb.move_to(p(3.0, 5.0));
            pb.line_to(p(21.0, 5.0));
            pb.line_to(p(21.0, 16.5));
            pb.line_to(p(3.0, 16.5));
            pb.close();
            pb.move_to(p(12.0, 16.5));
            pb.line_to(p(12.0, 19.5));
            pb.move_to(p(8.0, 20.5));
            pb.line_to(p(16.0, 20.5));
        }
        OverlayIcon::Window => {
            pb.move_to(p(3.5, 5.0));
            pb.line_to(p(20.5, 5.0));
            pb.line_to(p(20.5, 19.0));
            pb.line_to(p(3.5, 19.0));
            pb.close();
            pb.move_to(p(3.5, 9.0));
            pb.line_to(p(20.5, 9.0));
            push_circle(&mut pb, 6.4, 7.0, 0.7, 10);
            push_circle(&mut pb, 9.2, 7.0, 0.7, 10);
        }
        OverlayIcon::Settings => {
            push_circle(&mut pb, 12.0, 12.0, 3.2, 20);
            push_circle(&mut pb, 12.0, 12.0, 5.8, 24);
            for index in 0..8 {
                let angle = index as f32 / 8.0 * std::f32::consts::TAU;
                let (sin, cos) = angle.sin_cos();
                pb.move_to(p(12.0 + 6.9 * cos, 12.0 + 6.9 * sin));
                pb.line_to(p(12.0 + 9.3 * cos, 12.0 + 9.3 * sin));
            }
        }
        OverlayIcon::Move => {
            pb.move_to(p(12.0, 3.5));
            pb.line_to(p(12.0, 20.5));
            pb.move_to(p(3.5, 12.0));
            pb.line_to(p(20.5, 12.0));
            pb.move_to(p(9.0, 6.5));
            pb.line_to(p(12.0, 3.5));
            pb.line_to(p(15.0, 6.5));
            pb.move_to(p(9.0, 17.5));
            pb.line_to(p(12.0, 20.5));
            pb.line_to(p(15.0, 17.5));
            pb.move_to(p(6.5, 9.0));
            pb.line_to(p(3.5, 12.0));
            pb.line_to(p(6.5, 15.0));
            pb.move_to(p(17.5, 9.0));
            pb.line_to(p(20.5, 12.0));
            pb.line_to(p(17.5, 15.0));
        }
        OverlayIcon::Ocr => {
            push_circle(&mut pb, 10.5, 10.5, 5.6, 28);
            pb.move_to(p(14.8, 14.8));
            pb.line_to(p(20.5, 20.5));
            pb.move_to(p(8.0, 10.5));
            pb.line_to(p(13.0, 10.5));
            pb.move_to(p(10.5, 8.0));
            pb.line_to(p(10.5, 13.0));
        }
        OverlayIcon::Folder => {
            pb.move_to(p(3.0, 7.0));
            pb.line_to(p(9.2, 7.0));
            pb.line_to(p(11.2, 9.2));
            pb.line_to(p(21.0, 9.2));
            pb.line_to(p(21.0, 19.0));
            pb.line_to(p(3.0, 19.0));
            pb.close();
        }
        OverlayIcon::Share => {
            pb.move_to(p(5.0, 11.5));
            pb.line_to(p(5.0, 20.0));
            pb.line_to(p(18.5, 20.0));
            pb.line_to(p(18.5, 11.5));
            pb.move_to(p(11.5, 12.5));
            pb.line_to(p(20.0, 4.0));
            pb.move_to(p(13.5, 4.0));
            pb.line_to(p(20.0, 4.0));
            pb.line_to(p(20.0, 10.5));
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
    if let Some(fill) = fill_pb
        && let Ok(path) = fill.build()
    {
        window.paint_path(path, color);
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OverlayMetrics {
    pub(crate) compact: bool,
    pub(crate) button: f32,
    pub(crate) gap: f32,
    pub(crate) pad_x: f32,
    pub(crate) pad_y: f32,
    pub(crate) border: f32,
    pub(crate) finalizer_h: f32,
    pub(crate) size_w: f32,
    pub(crate) accept_w: f32,
    pub(crate) cancel_w: f32,
    pub(crate) save_w: f32,
    pub(crate) copy_w: f32,
    pub(crate) record_w: f32,
    pub(crate) options_h: f32,
    pub(crate) option_step: f32,
    pub(crate) option_value_w: f32,
    pub(crate) swatch: f32,
}

impl OverlayMetrics {
    pub(crate) fn new(compact: bool) -> Self {
        if compact {
            Self {
                compact,
                button: 18.0,
                gap: 2.0,
                pad_x: 4.0,
                pad_y: 2.0,
                border: 1.0,
                finalizer_h: 24.0,
                size_w: 56.0,
                accept_w: 66.0,
                cancel_w: 64.0,
                save_w: 24.0,
                copy_w: 24.0,
                record_w: 62.0,
                options_h: 22.0,
                option_step: 16.0,
                option_value_w: 36.0,
                swatch: 16.0,
            }
        } else {
            Self {
                compact,
                button: 30.0,
                gap: 4.0,
                pad_x: 6.0,
                pad_y: 4.0,
                border: 1.0,
                finalizer_h: 40.0,
                size_w: 104.0,
                accept_w: 88.0,
                cancel_w: 88.0,
                save_w: 32.0,
                copy_w: 32.0,
                record_w: 100.0,
                options_h: 32.0,
                option_step: 22.0,
                option_value_w: 46.0,
                swatch: 20.0,
            }
        }
    }

    pub(crate) fn annotation_width(&self) -> f32 {
        13.0 * self.button + 1.0 + 13.0 * self.gap + 2.0 * self.pad_x + 2.0 * self.border
    }

    pub(crate) fn annotation_height(&self) -> f32 {
        self.button + 2.0 * self.pad_y + 2.0 * self.border
    }

    pub(crate) fn finalizer_width(&self, record_mode: bool) -> f32 {
        if record_mode {
            self.size_w
                + self.record_w
                + self.cancel_w
                + 2.0 * self.gap
                + 2.0 * self.pad_x
                + 2.0 * self.border
        } else {
            self.size_w
                + self.accept_w
                + self.cancel_w
                + self.save_w
                + self.copy_w
                + 4.0 * self.gap
                + 2.0 * self.pad_x
                + 2.0 * self.border
        }
    }

    pub(crate) fn options_width(&self, kind: ToolOptions) -> f32 {
        match kind {
            ToolOptions::None => 0.0,
            ToolOptions::Stroke | ToolOptions::Text => {
                if self.compact {
                    228.0
                } else {
                    312.0
                }
            }
            ToolOptions::Effect => {
                if self.compact {
                    124.0
                } else {
                    156.0
                }
            }
            ToolOptions::Number => {
                if self.compact {
                    136.0
                } else {
                    176.0
                }
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct OverlayLayout {
    finalizer_pos: Option<(f32, f32)>,
    stack_pos: Option<(f32, f32)>,
    stack_options_above: bool,
    options_kind: ToolOptions,
    annotation_w: f32,
    annotation_h: f32,
    options_w: f32,
    options_h: f32,
    finalizer_w: f32,
    finalizer_h: f32,
}

fn layout_overlays(
    viewport_w: f32,
    viewport_h: f32,
    selection_local: Option<(f64, f64, f64, f64)>,
    allow_toolbars: bool,
    editor_visible: bool,
    record_mode: bool,
    options_kind: ToolOptions,
    metrics: &OverlayMetrics,
) -> OverlayLayout {
    let mut layout = OverlayLayout {
        finalizer_w: metrics.finalizer_width(record_mode),
        finalizer_h: metrics.finalizer_h,
        annotation_w: metrics.annotation_width(),
        annotation_h: metrics.annotation_height(),
        options_kind: if editor_visible {
            options_kind
        } else {
            ToolOptions::None
        },
        ..Default::default()
    };
    if !allow_toolbars {
        return layout;
    }
    let Some((sx, sy, sw, sh)) = selection_local else {
        return layout;
    };
    let sx = sx as f32;
    let sy = sy as f32;
    let sw = sw as f32;
    let sh = sh as f32;
    let margin = if metrics.compact { 4.0 } else { 8.0 };
    let gap = if metrics.compact { 3.0 } else { 6.0 };
    let center_x = sx + sw / 2.0;
    let clamp_x = |width: f32| -> f32 {
        (center_x - width / 2.0).clamp(margin, (viewport_w - width - margin).max(margin))
    };
    let finalizer_visible = editor_visible || record_mode;
    let mut finalizer_below = false;
    if finalizer_visible {
        let fx = clamp_x(layout.finalizer_w);
        let below = sy + sh + gap;
        let above = sy - gap - layout.finalizer_h;
        let fy = if below + layout.finalizer_h <= viewport_h - margin {
            finalizer_below = true;
            below
        } else if above >= margin {
            above
        } else {
            (viewport_h - layout.finalizer_h - margin).max(margin)
        };
        layout.finalizer_pos = Some((fx, fy));
    }
    if editor_visible {
        layout.options_w = metrics.options_width(layout.options_kind);
        layout.options_h = if layout.options_kind == ToolOptions::None {
            0.0
        } else {
            metrics.options_h
        };
        let stack_w = layout.annotation_w.max(layout.options_w);
        let stack_h = layout.annotation_h
            + if layout.options_h > 0.0 {
                2.0 + layout.options_h
            } else {
                0.0
            };
        let ax = clamp_x(stack_w);
        let above = sy - gap - stack_h;
        let below_selection = sy + sh + gap;
        let below_finalizer = if finalizer_below {
            layout
                .finalizer_pos
                .map(|(_, fy)| fy + layout.finalizer_h + gap)
        } else {
            None
        };
        let ay = if metrics.compact {
            if below_finalizer.is_some_and(|fy| fy + stack_h <= viewport_h - margin) {
                below_finalizer.unwrap_or(below_selection)
            } else if above >= margin {
                above
            } else if below_selection + stack_h <= viewport_h - margin {
                below_selection
            } else {
                (viewport_h - stack_h - margin).max(margin)
            }
        } else if above >= margin {
            above
        } else if below_finalizer.is_some_and(|fy| fy + stack_h <= viewport_h - margin) {
            below_finalizer.unwrap_or(below_selection)
        } else if below_selection + stack_h <= viewport_h - margin {
            below_selection
        } else {
            (viewport_h - stack_h - margin).max(margin)
        };
        layout.stack_pos = Some((ax, ay));
        layout.stack_options_above = ay + stack_h <= sy + 0.5;
    }
    layout
}

pub struct RegionOverlay {
    spec: OverlaySpec,
    config: OverlayConfig,
    state: SelectionState,
    cursor: CursorStyle,
    pointer_frame: Option<(f64, f64)>,
    focus_handle: FocusHandle,
    main_app: Entity<crate::app::SpecRustApp>,
    session: OverlaySession,
    rendered: bool,
    render_revision: u64,
    annotation_drag: Option<AnnotationDrag>,
    toolbar_logged: bool,
}

impl RegionOverlay {
    pub fn new(
        spec: OverlaySpec,
        config: OverlayConfig,
        initial: Option<FrameRect>,
        main_app: Entity<crate::app::SpecRustApp>,
        session: OverlaySession,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let view = Self {
            spec,
            config,
            state: SelectionState::new(initial),
            cursor: CursorStyle::Crosshair,
            pointer_frame: None,
            focus_handle,
            main_app,
            session,
            rendered: false,
            render_revision: 0,
            annotation_drag: None,
            toolbar_logged: false,
        };
        if let Some(probe) = probe_plan(&view.spec, &view.session) {
            eprintln!(
                "SPECRUST_REGION_PROBE overlay slice={},{},{},{} select={:?} cancel={} hold_ms={}",
                view.spec.slice.x,
                view.spec.slice.y,
                view.spec.slice.width,
                view.spec.slice.height,
                probe.select,
                probe.cancel,
                probe.hold_ms
            );
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(180))
                    .await;
                if probe.cancel {
                    let _ = this.update_in(cx, |overlay, window, cx| {
                        overlay.finish(None, window, cx);
                    });
                    return Ok::<(), anyhow::Error>(());
                }
                let Some(rect) = probe.select else {
                    return Ok(());
                };
                let _ = this.update_in(cx, |overlay, window, cx| {
                    overlay.state.set_selection(Some(rect));
                    overlay.sync_selection();
                    overlay.update_cursor();
                    if probe.hold_ms == 0 {
                        overlay.finish(Some(rect), window, cx);
                    } else {
                        cx.notify();
                    }
                });
                if probe.hold_ms > 0 {
                    cx.background_executor()
                        .timer(Duration::from_millis(probe.hold_ms))
                        .await;
                    let _ = this.update_in(cx, |overlay, window, cx| {
                        overlay.finish(Some(rect), window, cx);
                    });
                }
                Ok(())
            })
            .detach();
        }
        view
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn tolerance(&self, window: &Window) -> f64 {
        let viewport = window.viewport_size();
        let win_w = viewport.width.as_f32() as f64;
        let win_h = viewport.height.as_f32() as f64;
        if win_w <= 0.0 || win_h <= 0.0 {
            return 8.0;
        }
        let sx = self.spec.slice.width / win_w;
        let sy = self.spec.slice.height / win_h;
        9.0 * sx.max(sy)
    }

    fn local_to_frame(&self, position: Point<Pixels>, window: &Window) -> Option<(f64, f64)> {
        let viewport = window.viewport_size();
        let win_w = viewport.width.as_f32() as f64;
        let win_h = viewport.height.as_f32() as f64;
        if win_w <= 0.0 || win_h <= 0.0 {
            return None;
        }
        let x = position.x.as_f32() as f64 / win_w * self.spec.slice.width + self.spec.slice.x;
        let y = position.y.as_f32() as f64 / win_h * self.spec.slice.height + self.spec.slice.y;
        Some((
            x.clamp(self.spec.slice.x, self.spec.slice.right()),
            y.clamp(self.spec.slice.y, self.spec.slice.bottom()),
        ))
    }

    fn annotation_tool_active(&self) -> bool {
        self.config.editor
            && self.state.selection().is_some()
            && self.session.tool() != OverlayTool::None
    }

    fn update_cursor(&mut self) {
        self.cursor = if self.annotation_tool_active() {
            CursorStyle::Crosshair
        } else {
            self.state.cursor().gpui()
        };
    }

    fn sync_selection(&self) {
        self.session.set_selection(self.state.selection());
    }

    fn confirm_selection(&self) -> Option<FrameRect> {
        self.state.selection().or_else(|| self.session.selection())
    }

    fn notify_all_windows(&self, cx: &mut Context<Self>) {
        for handle in self.session.window_handles() {
            let _ = handle.update(cx, |root_view, _, cx| cx.notify(root_view.entity_id()));
        }
    }

    fn sync_annotated_render(&mut self) {
        let revision = self.session.revision();
        if self.render_revision == revision {
            return;
        }
        let slice = self.spec.slice;
        match self
            .session
            .crop_annotated(slice.x, slice.y, slice.width, slice.height)
        {
            Some((cropped, width, height)) => {
                match crate::app::render_image_from_rgba(width, height, &cropped) {
                    Ok(render) => {
                        self.spec.render = render;
                        self.render_revision = revision;
                    }
                    Err(error) => {
                        eprintln!("SPECRUST_REGION_RENDER_ERROR error={error}");
                        self.render_revision = revision;
                    }
                }
            }
            None => {
                eprintln!("SPECRUST_REGION_RENDER_ERROR error=empty_slice");
                self.render_revision = revision;
            }
        }
    }

    fn finish_outcome(
        &mut self,
        outcome: RegionOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.is_finished() {
            return;
        }
        self.session.mark_finished();
        match outcome {
            RegionOutcome::Selected(rect) => eprintln!(
                "SPECRUST_REGION_CONFIRMED x={:.2} y={:.2} width={:.2} height={:.2}",
                rect.x, rect.y, rect.width, rect.height
            ),
            RegionOutcome::Finalize(rect, action) => {
                let name = match action {
                    RegionFinalizeAction::OpenEditor => "editor",
                    RegionFinalizeAction::Save => "save",
                    RegionFinalizeAction::Copy => "copy",
                    RegionFinalizeAction::Record => "record",
                };
                eprintln!(
                    "SPECRUST_REGION_FINALIZE action={name} x={:.2} y={:.2} width={:.2} height={:.2}",
                    rect.x, rect.y, rect.width, rect.height
                );
            }
            RegionOutcome::Cancelled => eprintln!("SPECRUST_REGION_CANCELLED"),
        }
        self.main_app.update(cx, |app, cx| {
            app.finish_region_selection(outcome, cx);
        });
        window.remove_window();
    }

    fn finish(
        &mut self,
        selection: Option<FrameRect>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = match selection {
            Some(rect) => RegionOutcome::Selected(rect),
            None => RegionOutcome::Cancelled,
        };
        self.finish_outcome(outcome, window, cx);
    }

    fn finalize_action(
        &mut self,
        action: RegionFinalizeAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(selection) = self.confirm_selection() else {
            return;
        };
        self.finish_outcome(RegionOutcome::Finalize(selection, action), window, cx);
    }

    fn select_tool(&mut self, tool: OverlayTool, cx: &mut Context<Self>) {
        self.session.set_tool(tool);
        self.annotation_drag = None;
        self.update_cursor();
        eprintln!(
            "SPECRUST_REGION_TOOL tool={} color={} width={:.1}",
            tool.id(),
            TOOL_COLOR_NAMES[self.session.color_index()],
            self.session.stroke_width()
        );
        self.notify_all_windows(cx);
        cx.notify();
    }

    fn select_color(&mut self, index: usize, cx: &mut Context<Self>) {
        self.session.set_color_index(index);
        eprintln!(
            "SPECRUST_REGION_STYLE color={} width={:.1}",
            TOOL_COLOR_NAMES[self.session.color_index()],
            self.session.stroke_width()
        );
        self.notify_all_windows(cx);
        cx.notify();
    }

    fn adjust_stroke(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.session.adjust_stroke_width(delta);
        eprintln!(
            "SPECRUST_REGION_STYLE color={} width={:.1}",
            TOOL_COLOR_NAMES[self.session.color_index()],
            self.session.stroke_width()
        );
        self.notify_all_windows(cx);
        cx.notify();
    }

    fn adjust_strength(&mut self, delta: i32, cx: &mut Context<Self>) {
        let strength = self.session.adjust_strength(delta);
        eprintln!("SPECRUST_REGION_OPTION strength={strength}");
        self.notify_all_windows(cx);
        cx.notify();
    }

    fn adjust_marker(&mut self, delta: i32, cx: &mut Context<Self>) {
        let marker = self.session.adjust_marker(delta);
        eprintln!("SPECRUST_REGION_OPTION marker={marker}");
        self.notify_all_windows(cx);
        cx.notify();
    }

    fn undo_annotation(&mut self, cx: &mut Context<Self>) {
        if self.session.undo_annotation() {
            eprintln!("SPECRUST_REGION_UNDO revision={}", self.session.revision());
            self.notify_all_windows(cx);
        } else {
            eprintln!("SPECRUST_REGION_UNDO available=false");
        }
        cx.notify();
    }

    fn redo_annotation(&mut self, cx: &mut Context<Self>) {
        if self.session.redo_annotation() {
            eprintln!("SPECRUST_REGION_REDO revision={}", self.session.revision());
            self.notify_all_windows(cx);
        } else {
            eprintln!("SPECRUST_REGION_REDO available=false");
        }
        cx.notify();
    }

    fn commit_annotation(
        &mut self,
        before: Vec<u8>,
        after: Vec<u8>,
        detail: &str,
        cx: &mut Context<Self>,
    ) {
        self.session.push_undo(before, after);
        eprintln!(
            "SPECRUST_REGION_ANNOTATION {detail} revision={}",
            self.session.revision()
        );
        self.notify_all_windows(cx);
        cx.notify();
    }

    fn place_text(&mut self, point: (f64, f64), cx: &mut Context<Self>) {
        let Some(selection) = self.state.selection() else {
            return;
        };
        let origin = clamp_point(point, selection);
        let color = color_rgba(self.session.color_hex(), 255);
        let font_size = self.session.annotation_text_size();
        match crate::app::request_annotation_text() {
            Ok(Some(text)) => {
                let (frame_width, frame_height) = self.session.frame_size();
                let before = self.session.annotated_rgba();
                let Some(mut canvas) =
                    SelectionCanvas::extract(&before, frame_width, frame_height, selection)
                else {
                    eprintln!("SPECRUST_REGION_ANNOTATION_ERROR tool=text error=empty_selection");
                    return;
                };
                let local = canvas.to_local(origin);
                match annotate::draw_text(
                    &mut canvas.pixels,
                    canvas.width,
                    canvas.height,
                    local,
                    &text,
                    color,
                    font_size,
                ) {
                    Ok(()) => {
                        let mut after = before.clone();
                        if !canvas.paste_into(&mut after, frame_width, frame_height) {
                            eprintln!(
                                "SPECRUST_REGION_ANNOTATION_ERROR tool=text error=paste_failed"
                            );
                            return;
                        }
                        let detail = format!(
                            "tool=text x={:.1} y={:.1} size={:.0} chars={}",
                            origin.0,
                            origin.1,
                            font_size,
                            text.chars().count()
                        );
                        self.commit_annotation(before, after, &detail, cx);
                    }
                    Err(error) => {
                        eprintln!("SPECRUST_REGION_ANNOTATION_ERROR tool=text error={error}");
                    }
                }
            }
            Ok(None) => eprintln!("SPECRUST_REGION_ANNOTATION_CANCELLED tool=text"),
            Err(error) => {
                eprintln!("SPECRUST_REGION_ANNOTATION_ERROR tool=text error={error}");
            }
        }
    }

    fn place_number(&mut self, point: (f64, f64), cx: &mut Context<Self>) {
        let Some(selection) = self.state.selection() else {
            return;
        };
        let center = clamp_point(point, selection);
        let (frame_width, frame_height) = self.session.frame_size();
        let before = self.session.annotated_rgba();
        let Some(mut canvas) =
            SelectionCanvas::extract(&before, frame_width, frame_height, selection)
        else {
            eprintln!("SPECRUST_REGION_ANNOTATION_ERROR tool=number error=empty_selection");
            return;
        };
        let number = self.session.next_marker();
        let stroke_width = self.session.stroke_width();
        let local = canvas.to_local(center);
        match annotate::draw_number_marker(
            &mut canvas.pixels,
            canvas.width,
            canvas.height,
            local,
            number,
            stroke_width,
        ) {
            Ok(()) => {
                let mut after = before.clone();
                if !canvas.paste_into(&mut after, frame_width, frame_height) {
                    eprintln!("SPECRUST_REGION_ANNOTATION_ERROR tool=number error=paste_failed");
                    return;
                }
                let detail = format!(
                    "tool=number marker={} x={:.1} y={:.1} width={:.1}",
                    number, center.0, center.1, stroke_width
                );
                self.commit_annotation(before, after, &detail, cx);
            }
            Err(error) => {
                eprintln!("SPECRUST_REGION_ANNOTATION_ERROR tool=number error={error}");
            }
        }
    }

    fn start_annotation_drag(&mut self, point: (f64, f64), selection: FrameRect) {
        let point = clamp_point(point, selection);
        self.annotation_drag = Some(AnnotationDrag {
            start: point,
            current: point,
            points: vec![point],
        });
    }

    fn commit_annotation_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.annotation_drag.take() else {
            return;
        };
        let Some(selection) = self.state.selection() else {
            return;
        };
        let tool = self.session.tool();
        let (frame_width, frame_height) = self.session.frame_size();
        let before = self.session.annotated_rgba();
        let Some(mut canvas) =
            SelectionCanvas::extract(&before, frame_width, frame_height, selection)
        else {
            return;
        };
        let color = self.session.annotation_color();
        let stroke_width = self.session.annotation_stroke().max(1.0);
        let detail = match tool {
            OverlayTool::Freehand | OverlayTool::Highlighter => {
                let mut points = drag.points.clone();
                if points.last().is_none_or(|last| {
                    (last.0 - drag.current.0).abs() > 0.01 || (last.1 - drag.current.1).abs() > 0.01
                }) {
                    points.push(drag.current);
                }
                if points.len() < 2 {
                    return;
                }
                let local_points: Vec<(f64, f64)> =
                    points.iter().map(|point| canvas.to_local(*point)).collect();
                annotate::draw_polyline(
                    &mut canvas.pixels,
                    canvas.width,
                    canvas.height,
                    &local_points,
                    color,
                    stroke_width,
                );
                format!(
                    "tool={} points={} width={:.1}",
                    tool.id(),
                    points.len(),
                    stroke_width
                )
            }
            _ => {
                let Some(shape) = tool.shape() else {
                    return;
                };
                if (drag.current.0 - drag.start.0).abs() < 1.0
                    && (drag.current.1 - drag.start.1).abs() < 1.0
                {
                    return;
                }
                let local_start = canvas.to_local(drag.start);
                let local_current = canvas.to_local(drag.current);
                annotate::apply_shape_styled_with_effect(
                    &mut canvas.pixels,
                    canvas.width,
                    canvas.height,
                    shape,
                    local_start,
                    local_current,
                    color,
                    stroke_width,
                    self.session.blur_radius(),
                    self.session.pixelate_block(),
                );
                format!(
                    "tool={} x0={:.1} y0={:.1} x1={:.1} y1={:.1} width={:.1}",
                    tool.id(),
                    drag.start.0,
                    drag.start.1,
                    drag.current.0,
                    drag.current.1,
                    stroke_width
                )
            }
        };
        let mut after = before.clone();
        if !canvas.paste_into(&mut after, frame_width, frame_height) {
            eprintln!(
                "SPECRUST_REGION_ANNOTATION_ERROR tool={} error=paste_failed",
                tool.id()
            );
            return;
        }
        self.commit_annotation(before, after, &detail, cx);
    }

    fn icon_button(
        id: String,
        icon: OverlayIcon,
        tooltip: &'static str,
        size: f32,
        checked: bool,
        enabled: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement + 'static {
        let icon_color = if enabled {
            breeze_text()
        } else {
            breeze_disabled_text()
        };
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(size))
            .h(px(size))
            .rounded_md()
            .bg(if checked {
                rgb(BREEZE_HIGHLIGHT)
            } else {
                rgba(0x00000000)
            })
            .when(enabled, |style| style.cursor_pointer())
            .hover(move |style| {
                if checked {
                    style.bg(rgb(0x2d9bd4))
                } else {
                    style.bg(breeze_hover_bg())
                }
            })
            .tooltip(move |_, cx| {
                cx.new(|_| OverlayTooltip {
                    text: tooltip.to_string(),
                })
                .into()
            })
            .tooltip_show_delay(TOOLTIP_DELAY)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if enabled {
                    on_click(this, event, window, cx);
                }
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| paint_icon(window, bounds, icon, icon_color),
                )
                .size_full(),
            )
    }

    fn icon_action_button(
        id: &'static str,
        icon: OverlayIcon,
        tooltip: &'static str,
        width: f32,
        height: f32,
        icon_color: gpui::Rgba,
        hover_bg: gpui::Rgba,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement + 'static {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(width))
            .h(px(height))
            .rounded_md()
            .bg(rgba(0x00000000))
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .tooltip(move |_, cx| {
                cx.new(|_| OverlayTooltip {
                    text: tooltip.to_string(),
                })
                .into()
            })
            .tooltip_show_delay(TOOLTIP_DELAY)
            .on_click(cx.listener(on_click))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| paint_icon(window, bounds, icon, icon_color),
                )
                .size_full(),
            )
    }

    fn text_icon_button(
        id: &'static str,
        icon: OverlayIcon,
        label: &'static str,
        tooltip: &'static str,
        width: f32,
        height: f32,
        compact: bool,
        icon_color: gpui::Rgba,
        text_color: gpui::Rgba,
        hover_bg: gpui::Rgba,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement + 'static {
        let icon_size = if compact { 12.0 } else { 18.0 };
        let base = div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .w(px(width))
            .h(px(height))
            .rounded_md()
            .bg(rgba(0x00000000))
            .text_color(text_color)
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .tooltip(move |_, cx| {
                cx.new(|_| OverlayTooltip {
                    text: tooltip.to_string(),
                })
                .into()
            })
            .tooltip_show_delay(TOOLTIP_DELAY)
            .on_click(cx.listener(on_click))
            .child(
                div().w(px(icon_size)).h(px(icon_size)).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_icon(window, bounds, icon, icon_color),
                    )
                    .size_full(),
                ),
            )
            .child(label);
        if compact {
            base.gap_0p5().text_xs()
        } else {
            base.gap_1().text_sm()
        }
    }

    fn color_swatch_button(
        index: usize,
        selected: bool,
        metrics: &OverlayMetrics,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + 'static {
        let inner = (metrics.swatch - 4.0).max(8.0);
        div()
            .id(format!("region-color-{index}"))
            .flex()
            .items_center()
            .justify_center()
            .w(px(metrics.swatch))
            .h(px(metrics.swatch))
            .rounded_full()
            .border_1()
            .border_color(if selected {
                rgb(0xfcfcfc)
            } else {
                rgba(0x00000000)
            })
            .cursor_pointer()
            .hover(|style| style.bg(breeze_hover_bg()))
            .tooltip(move |_, cx| {
                cx.new(|_| OverlayTooltip {
                    text: format!("Cor: {}", TOOL_COLOR_NAMES[index]),
                })
                .into()
            })
            .tooltip_show_delay(TOOLTIP_DELAY)
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.select_color(index, cx);
            }))
            .child(
                div()
                    .w(px(inner))
                    .h(px(inner))
                    .rounded_full()
                    .bg(rgb(TOOL_COLORS[index]))
                    .border_1()
                    .border_color(rgba(0xfcfcfc4d)),
            )
    }

    fn options_panel(
        kind: ToolOptions,
        metrics: &OverlayMetrics,
        color_index: usize,
        stroke_width: u32,
        strength: u32,
        marker: u32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + 'static {
        let (label, value, is_stroke, can_dec, can_inc) = match kind {
            ToolOptions::Stroke => (
                "Traço:",
                format!("{stroke_width} px"),
                true,
                stroke_width > STROKE_WIDTH_MIN,
                stroke_width < STROKE_WIDTH_MAX,
            ),
            ToolOptions::Text => (
                "Tamanho:",
                format!("{:.0} px", tool_text_size(stroke_width as f64)),
                true,
                stroke_width > STROKE_WIDTH_MIN,
                stroke_width < STROKE_WIDTH_MAX,
            ),
            ToolOptions::Effect => (
                "Força:",
                strength.to_string(),
                false,
                strength > STRENGTH_MIN,
                strength < STRENGTH_MAX,
            ),
            ToolOptions::Number => (
                "Número:",
                marker.to_string(),
                false,
                marker > MARKER_MIN,
                marker < MARKER_MAX,
            ),
            ToolOptions::None => ("", String::new(), false, false, false),
        };
        let step = metrics.option_step;
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .w(px(metrics.options_width(kind)))
            .h(px(metrics.options_h))
            .rounded_md()
            .bg(breeze_toolbar_bg())
            .border_1()
            .border_color(breeze_toolbar_border())
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
        row = if metrics.compact {
            row.px_1().gap_0p5()
        } else {
            row.px_1p5().gap_1()
        };
        row = row
            .child(
                div()
                    .when(metrics.compact, |el| el.text_xs())
                    .when(!metrics.compact, |el| el.text_sm())
                    .text_color(breeze_text())
                    .child(label),
            )
            .child(Self::icon_action_button(
                "region-option-minus",
                OverlayIcon::Minus,
                "Diminuir",
                step,
                step,
                if can_dec {
                    breeze_text()
                } else {
                    breeze_disabled_text()
                },
                breeze_hover_bg(),
                cx,
                move |this, _, _, cx| {
                    if can_dec {
                        match kind {
                            ToolOptions::Stroke | ToolOptions::Text => this.adjust_stroke(-1, cx),
                            ToolOptions::Effect => this.adjust_strength(-1, cx),
                            ToolOptions::Number => this.adjust_marker(-1, cx),
                            ToolOptions::None => {}
                        }
                    }
                },
            ))
            .child(
                div()
                    .when(metrics.compact, |el| el.text_xs())
                    .when(!metrics.compact, |el| el.text_sm())
                    .w(px(metrics.option_value_w))
                    .flex()
                    .justify_center()
                    .text_color(breeze_text())
                    .child(value),
            )
            .child(Self::icon_action_button(
                "region-option-plus",
                OverlayIcon::Plus,
                "Aumentar",
                step,
                step,
                if can_inc {
                    breeze_text()
                } else {
                    breeze_disabled_text()
                },
                breeze_hover_bg(),
                cx,
                move |this, _, _, cx| {
                    if can_inc {
                        match kind {
                            ToolOptions::Stroke | ToolOptions::Text => this.adjust_stroke(1, cx),
                            ToolOptions::Effect => this.adjust_strength(1, cx),
                            ToolOptions::Number => this.adjust_marker(1, cx),
                            ToolOptions::None => {}
                        }
                    }
                },
            ));
        if is_stroke {
            row = row
                .child(
                    div()
                        .w(px(1.0))
                        .h(px(if metrics.compact { 12.0 } else { 16.0 }))
                        .bg(breeze_toolbar_border()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .when(metrics.compact, |el| el.gap_0p5())
                        .when(!metrics.compact, |el| el.gap_1())
                        .children({
                            let mut swatches = Vec::with_capacity(TOOL_COLORS.len());
                            for index in 0..TOOL_COLORS.len() {
                                swatches.push(
                                    Self::color_swatch_button(
                                        index,
                                        color_index == index,
                                        metrics,
                                        cx,
                                    )
                                    .into_any_element(),
                                );
                            }
                            swatches
                        }),
                );
        }
        row
    }

    fn on_undo_click(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.undo_annotation(cx);
    }

    fn on_redo_click(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.redo_annotation(cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.is_finished() || event.button != MouseButton::Left {
            return;
        }
        let Some(point) = self.local_to_frame(event.position, window) else {
            return;
        };
        window.focus(&self.focus_handle, cx);
        if self.annotation_tool_active()
            && let Some(selection) = self.state.selection()
            && selection.contains_point(point)
        {
            match self.session.tool() {
                OverlayTool::Text => {
                    self.place_text(point, cx);
                    window.focus(&self.focus_handle, cx);
                }
                OverlayTool::Number => self.place_number(point, cx),
                _ => self.start_annotation_drag(point, selection),
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if event.click_count >= 2
            && let Some(selection) = self.confirm_selection()
        {
            self.finish(Some(selection), window, cx);
            return;
        }
        let tolerance = self.tolerance(window);
        if self
            .state
            .on_mouse_down(point, self.spec.slice, tolerance, event.click_count >= 2)
        {
            let selection = self.confirm_selection();
            self.finish(selection, window, cx);
            return;
        }
        self.sync_selection();
        self.update_cursor();
        cx.stop_propagation();
        cx.notify();
    }

    fn on_right_mouse_down(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.is_finished() {
            return;
        }
        if self.annotation_drag.is_some() {
            self.annotation_drag = None;
            cx.notify();
            return;
        }
        self.finish(None, window, cx);
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.is_finished() {
            return;
        }
        let Some(point) = self.local_to_frame(event.position, window) else {
            return;
        };
        self.pointer_frame = Some(point);
        if self.annotation_drag.is_some() {
            let tool = self.session.tool();
            let selection = self.state.selection();
            if let Some(selection) = selection
                && let Some(drag) = self.annotation_drag.as_mut()
            {
                let point = clamp_point(point, selection);
                drag.current = point;
                if matches!(tool, OverlayTool::Freehand | OverlayTool::Highlighter) {
                    let should_push = drag.points.last().is_none_or(|last| {
                        let dx = point.0 - last.0;
                        let dy = point.1 - last.1;
                        dx * dx + dy * dy >= 4.0
                    });
                    if should_push {
                        drag.points.push(point);
                    }
                }
            } else {
                self.annotation_drag = None;
            }
            cx.notify();
            return;
        }
        if self.annotation_tool_active() {
            if self.cursor != CursorStyle::Crosshair {
                self.cursor = CursorStyle::Crosshair;
                cx.notify();
            }
            return;
        }
        let tolerance = self.tolerance(window);
        let changed = self.state.on_mouse_move(point, self.spec.slice, tolerance);
        if changed {
            self.sync_selection();
        }
        self.state.update_hover(point, tolerance);
        let new_cursor = self.state.cursor().gpui();
        let cursor_changed = self.cursor != new_cursor;
        self.cursor = new_cursor;
        if changed || cursor_changed || self.state.dragging_create() {
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.is_finished() || event.button != MouseButton::Left {
            return;
        }
        let Some(point) = self.local_to_frame(event.position, window) else {
            return;
        };
        if self.annotation_drag.is_some() {
            let selection = self.state.selection();
            if let Some(selection) = selection
                && let Some(drag) = self.annotation_drag.as_mut()
            {
                drag.current = clamp_point(point, selection);
            } else {
                self.annotation_drag = None;
            }
            self.commit_annotation_drag(cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.annotation_tool_active() {
            cx.notify();
            return;
        }
        if let Some(selection) = self.state.on_mouse_up(
            point,
            self.spec.slice,
            self.config.release_to_capture && !self.config.record_mode,
        ) {
            self.finish(Some(selection), window, cx);
            return;
        }
        self.sync_selection();
        self.state.update_hover(point, self.tolerance(window));
        self.update_cursor();
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.is_finished() {
            return;
        }
        let key = event.keystroke.key.as_str();
        if event.keystroke.modifiers.control && matches!(key, "z" | "y") {
            if !event.is_held {
                if event.keystroke.modifiers.shift || key == "y" {
                    self.redo_annotation(cx);
                } else {
                    self.undo_annotation(cx);
                }
            }
            cx.stop_propagation();
            return;
        }
        match key {
            "escape" => {
                if !event.is_held {
                    if self.annotation_drag.is_some() {
                        self.annotation_drag = None;
                        cx.notify();
                    } else {
                        self.finish(None, window, cx);
                    }
                }
            }
            "enter" | "return" | "kp_enter" => {
                if !event.is_held
                    && let Some(selection) = self.confirm_selection()
                {
                    self.finish(Some(selection), window, cx);
                }
            }
            "left" | "right" | "up" | "down" => {
                if self.annotation_tool_active() {
                    return;
                }
                let step = if event.keystroke.modifiers.shift {
                    1.0
                } else {
                    10.0
                };
                let (dx, dy) = match key {
                    "left" => (-step, 0.0),
                    "right" => (step, 0.0),
                    "up" => (0.0, -step),
                    "down" => (0.0, step),
                    _ => (0.0, 0.0),
                };
                let changed = if event.keystroke.modifiers.alt {
                    self.state.resize_by(dx, dy, self.spec.slice)
                } else {
                    self.state.move_by(dx, dy, self.spec.slice)
                };
                if changed {
                    self.sync_selection();
                    self.update_cursor();
                    cx.notify();
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn selection_to_local(
    selection: FrameRect,
    slice: FrameRect,
    bounds: Bounds<Pixels>,
) -> Option<(f64, f64, f64, f64)> {
    if slice.width <= 0.0 || slice.height <= 0.0 {
        return None;
    }
    let win_w = bounds.size.width.as_f32() as f64;
    let win_h = bounds.size.height.as_f32() as f64;
    if win_w <= 0.0 || win_h <= 0.0 {
        return None;
    }
    let left = bounds.origin.x.as_f32() as f64 + (selection.x - slice.x) / slice.width * win_w;
    let top = bounds.origin.y.as_f32() as f64 + (selection.y - slice.y) / slice.height * win_h;
    let width = selection.width / slice.width * win_w;
    let height = selection.height / slice.height * win_h;
    Some((left, top, width, height))
}

fn frame_point_to_local(
    point: (f64, f64),
    slice: FrameRect,
    bounds: Bounds<Pixels>,
) -> Option<(f64, f64)> {
    if slice.width <= 0.0 || slice.height <= 0.0 {
        return None;
    }
    let win_w = bounds.size.width.as_f32() as f64;
    let win_h = bounds.size.height.as_f32() as f64;
    Some((
        bounds.origin.x.as_f32() as f64 + (point.0 - slice.x) / slice.width * win_w,
        bounds.origin.y.as_f32() as f64 + (point.1 - slice.y) / slice.height * win_h,
    ))
}

fn paint_quad(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    background: gpui::Rgba,
    border_width: Pixels,
    border_color: gpui::Rgba,
) {
    window.paint_quad(quad(
        bounds,
        px(0.0),
        background,
        border_width,
        border_color,
        BorderStyle::Solid,
    ));
}

#[derive(Debug, Clone)]
struct AnnotationPreview {
    tool: OverlayTool,
    start: (f64, f64),
    current: (f64, f64),
    points: Vec<(f64, f64)>,
    color: [u8; 4],
    stroke_width: f64,
}

fn paint_annotation_preview(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    slice: FrameRect,
    preview: &AnnotationPreview,
) {
    let Some((sx, sy)) = frame_point_to_local(preview.start, slice, bounds) else {
        return;
    };
    let Some((cx, cy)) = frame_point_to_local(preview.current, slice, bounds) else {
        return;
    };
    let win_w = bounds.size.width.as_f32() as f64;
    let scale = if slice.width > 0.0 {
        win_w / slice.width
    } else {
        1.0
    };
    let stroke = px((preview.stroke_width * scale).max(1.0) as f32);
    let color = color_gpui(preview.color);
    match preview.tool {
        OverlayTool::Freehand | OverlayTool::Highlighter => {
            let mut points = preview.points.clone();
            if points.last().is_none_or(|last| {
                (last.0 - preview.current.0).abs() > 0.01
                    || (last.1 - preview.current.1).abs() > 0.01
            }) {
                points.push(preview.current);
            }
            if points.len() < 2 {
                return;
            }
            let mut builder = PathBuilder::stroke(stroke);
            let mut first = true;
            for frame_point in points {
                let Some((x, y)) = frame_point_to_local(frame_point, slice, bounds) else {
                    continue;
                };
                if first {
                    builder.move_to(point(px(x as f32), px(y as f32)));
                    first = false;
                } else {
                    builder.line_to(point(px(x as f32), px(y as f32)));
                }
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        OverlayTool::Line => {
            let mut builder = PathBuilder::stroke(stroke);
            builder.move_to(point(px(sx as f32), px(sy as f32)));
            builder.line_to(point(px(cx as f32), px(cy as f32)));
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        OverlayTool::Arrow => {
            let mut builder = PathBuilder::stroke(stroke);
            builder.move_to(point(px(sx as f32), px(sy as f32)));
            builder.line_to(point(px(cx as f32), px(cy as f32)));
            let angle = (cy - sy).atan2(cx - sx);
            let head = 14.0_f64.max(stroke_width_f64(stroke) * 3.0);
            for offset in [0.45_f64, -0.45_f64] {
                let hx = cx - head * (angle + offset).cos();
                let hy = cy - head * (angle + offset).sin();
                builder.move_to(point(px(cx as f32), px(cy as f32)));
                builder.line_to(point(px(hx as f32), px(hy as f32)));
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        OverlayTool::Rectangle => {
            let mut builder = PathBuilder::stroke(stroke);
            builder.move_to(point(px(sx as f32), px(sy as f32)));
            builder.line_to(point(px(cx as f32), px(sy as f32)));
            builder.line_to(point(px(cx as f32), px(cy as f32)));
            builder.line_to(point(px(sx as f32), px(cy as f32)));
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        OverlayTool::Ellipse => {
            let mut builder = PathBuilder::stroke(stroke);
            let center_x = (sx + cx) / 2.0;
            let center_y = (sy + cy) / 2.0;
            let radius_x = (cx - sx).abs() / 2.0;
            let radius_y = (cy - sy).abs() / 2.0;
            if radius_x <= 0.0 || radius_y <= 0.0 {
                return;
            }
            for step in 0..=40 {
                let theta = step as f64 / 40.0 * std::f64::consts::TAU;
                let x = center_x + radius_x * theta.cos();
                let y = center_y + radius_y * theta.sin();
                if step == 0 {
                    builder.move_to(point(px(x as f32), px(y as f32)));
                } else {
                    builder.line_to(point(px(x as f32), px(y as f32)));
                }
            }
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        OverlayTool::Blur | OverlayTool::Pixelate => {
            let left = sx.min(cx);
            let top = sy.min(cy);
            let width = (cx - sx).abs();
            let height = (cy - sy).abs();
            if width > 0.0 && height > 0.0 {
                window.paint_quad(quad(
                    Bounds::new(
                        point(px(left as f32), px(top as f32)),
                        size(px(width as f32), px(height as f32)),
                    ),
                    px(0.0),
                    rgba(0x3daee933),
                    px(2.0),
                    rgb(0x3daee9),
                    BorderStyle::Solid,
                ));
            }
        }
        OverlayTool::None | OverlayTool::Text | OverlayTool::Number => {}
    }
}

fn stroke_width_f64(stroke: Pixels) -> f64 {
    stroke.as_f32() as f64
}

impl Render for RegionOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_annotated_render();
        let selection = self.state.selection();
        let slice = self.spec.slice;
        let light_mask = self.config.light_mask;
        let dragging_create = self.state.dragging_create();
        let state_dragging = self.state.is_dragging();
        let pointer_frame = self.pointer_frame;
        let viewport = window.viewport_size();
        if !self.rendered && viewport.width > px(1.0) && viewport.height > px(1.0) {
            self.rendered = true;
            eprintln!(
                "SPECRUST_REGION_RENDERED slice={:.0},{:.0},{:.0},{:.0} viewport={}x{}",
                slice.x,
                slice.y,
                slice.width,
                slice.height,
                viewport.width.as_f32() as i32,
                viewport.height.as_f32() as i32
            );
        }
        let viewport_w = viewport.width.as_f32();
        let viewport_h = viewport.height.as_f32();
        let compact = viewport.width < px(640.0) || viewport.height < px(420.0);
        let metrics = OverlayMetrics::new(compact);
        let bounds = Bounds::new(point(px(0.0), px(0.0)), viewport);
        let local_selection = selection.and_then(|rect| selection_to_local(rect, slice, bounds));
        let editor_active = self.config.editor && !self.config.release_to_capture;
        let selected_tool = self.session.tool();
        let annotation_active = self.annotation_tool_active();
        let options_kind = if editor_active && selection.is_some() {
            selected_tool.options_kind()
        } else {
            ToolOptions::None
        };
        let layout = layout_overlays(
            viewport_w,
            viewport_h,
            local_selection,
            !state_dragging && self.annotation_drag.is_none(),
            editor_active,
            self.config.record_mode,
            options_kind,
            &metrics,
        );
        let toolbar_visible = layout.finalizer_pos.is_some() || layout.stack_pos.is_some();
        if toolbar_visible && !self.toolbar_logged {
            self.toolbar_logged = true;
            eprintln!(
                "SPECRUST_REGION_TOOLBAR visible=true tools={} viewport={}x{} selected={:?} mode={}",
                OverlayTool::ALL.len(),
                viewport_w as i32,
                viewport_h as i32,
                selection,
                if self.config.record_mode {
                    "record"
                } else {
                    "screenshot"
                }
            );
        }
        let color_index = self.session.color_index();
        let stroke_width_value = self.session.stroke_width_value();
        let strength_value = self.session.strength_value();
        let marker_value = self.session.peek_marker();
        let annotation_preview = self.annotation_drag.as_ref().map(|drag| AnnotationPreview {
            tool: selected_tool,
            start: drag.start,
            current: drag.current,
            points: drag.points.clone(),
            color: self.session.annotation_color(),
            stroke_width: self.session.annotation_stroke(),
        });
        let render_image = self.spec.render.clone();
        let mask_color = if light_mask {
            rgba(0xffffff80)
        } else {
            rgba(0x00000080)
        };
        let selection_border_color = if annotation_active {
            rgb(0xfcfcfc)
        } else {
            rgb(BREEZE_HIGHLIGHT)
        };
        let show_handles = !annotation_active;
        let help_visible = selection.is_none();
        let help_text = if self.config.record_mode {
            "Clique e arraste para selecionar a área a gravar"
        } else {
            "Clique e arraste para selecionar a região"
        };
        let drag_label = if local_selection.is_some()
            && (dragging_create || (!editor_active && !self.config.record_mode))
        {
            local_selection.map(|(left, top, _width, height)| {
                let (l, t) = (left as f32, top as f32);
                let h = height as f32;
                let dims = selection
                    .map(|rect| {
                        format!(
                            "{}×{}",
                            rect.width.round().max(1.0) as u32,
                            rect.height.round().max(1.0) as u32
                        )
                    })
                    .unwrap_or_default();
                let clamp_left = l.clamp(8.0, (viewport_w - 100.0).max(8.0));
                let label_top = if t >= 32.0 {
                    t - 28.0
                } else {
                    (t + h + 6.0).min(viewport_h - 28.0)
                };
                div()
                    .absolute()
                    .left(px(clamp_left))
                    .top(px(label_top.max(8.0)))
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .bg(breeze_toolbar_bg())
                    .border_1()
                    .border_color(breeze_toolbar_border())
                    .shadow_md()
                    .text_xs()
                    .text_color(breeze_text())
                    .child(dims)
            })
        } else {
            None
        };
        let help_pill = if help_visible {
            let help_height = if compact { 42.0 } else { 62.0 };
            let help_top = ((viewport_h - help_height) / 2.0).max(8.0);
            let mut pill = div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_0p5()
                .px_4()
                .py_2()
                .rounded_md()
                .bg(breeze_toolbar_bg())
                .border_1()
                .border_color(breeze_toolbar_border())
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
            if compact {
                pill = pill.px_3().py_1();
            }
            Some(
                div()
                    .absolute()
                    .top(px(help_top))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        pill.child(
                            div()
                                .when(compact, |el| el.text_xs())
                                .when(!compact, |el| el.text_sm())
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(breeze_text())
                                .child(help_text),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(breeze_muted_text())
                                .child("Esc cancela"),
                        ),
                    ),
            )
        } else {
            None
        };
        let finalizer = layout.finalizer_pos.map(|(fx, fy)| {
            let dims = selection
                .map(|rect| {
                    format!(
                        "{}×{}",
                        rect.width.round().max(1.0) as u32,
                        rect.height.round().max(1.0) as u32
                    )
                })
                .unwrap_or_default();
            let size_label = div()
                .w(px(metrics.size_w))
                .flex()
                .justify_center()
                .when(compact, |el| el.text_xs())
                .when(!compact, |el| el.text_sm())
                .text_color(breeze_text())
                .child(dims);
            let mut bar = div()
                .id("region-finalizer")
                .absolute()
                .left(px(fx))
                .top(px(fy))
                .w(px(layout.finalizer_w))
                .h(px(layout.finalizer_h))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .rounded_md()
                .bg(breeze_toolbar_bg())
                .border_1()
                .border_color(breeze_toolbar_border())
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
            bar = if compact {
                bar.px_1().gap_0p5()
            } else {
                bar.px_1p5().gap_1()
            };
            bar = bar.child(size_label);
            if self.config.record_mode {
                bar = bar
                    .child(Self::text_icon_button(
                        "region-finalize-record",
                        OverlayIcon::Record,
                        "Gravar",
                        "Gravar região (Enter)",
                        metrics.record_w,
                        metrics.button,
                        compact,
                        rgb(BREEZE_RECORD),
                        breeze_text(),
                        rgba(0xda445326),
                        cx,
                        |this, _, window, cx| {
                            this.finalize_action(RegionFinalizeAction::Record, window, cx);
                        },
                    ))
                    .child(Self::text_icon_button(
                        "region-finalize-cancel",
                        OverlayIcon::Cancel,
                        "Cancelar",
                        "Cancelar (Esc)",
                        metrics.cancel_w,
                        metrics.button,
                        compact,
                        breeze_text(),
                        breeze_text(),
                        breeze_hover_bg(),
                        cx,
                        |this, _, window, cx| {
                            this.finish(None, window, cx);
                        },
                    ));
            } else {
                bar = bar
                    .child(Self::text_icon_button(
                        "region-finalize-accept",
                        OverlayIcon::Accept,
                        "Capturar",
                        "Capturar (Enter)",
                        metrics.accept_w,
                        metrics.button,
                        compact,
                        breeze_text(),
                        breeze_text(),
                        breeze_hover_bg(),
                        cx,
                        |this, _, window, cx| {
                            this.finalize_action(RegionFinalizeAction::OpenEditor, window, cx);
                        },
                    ))
                    .child(Self::text_icon_button(
                        "region-finalize-cancel",
                        OverlayIcon::Cancel,
                        "Cancelar",
                        "Cancelar (Esc)",
                        metrics.cancel_w,
                        metrics.button,
                        compact,
                        breeze_text(),
                        breeze_text(),
                        breeze_hover_bg(),
                        cx,
                        |this, _, window, cx| {
                            this.finish(None, window, cx);
                        },
                    ))
                    .child(Self::icon_action_button(
                        "region-finalize-save",
                        OverlayIcon::Save,
                        "Salvar",
                        metrics.save_w,
                        metrics.button,
                        breeze_text(),
                        breeze_hover_bg(),
                        cx,
                        |this, _, window, cx| {
                            this.finalize_action(RegionFinalizeAction::Save, window, cx);
                        },
                    ))
                    .child(Self::icon_action_button(
                        "region-finalize-copy",
                        OverlayIcon::Copy,
                        "Copiar imagem",
                        metrics.copy_w,
                        metrics.button,
                        breeze_text(),
                        breeze_hover_bg(),
                        cx,
                        |this, _, window, cx| {
                            this.finalize_action(RegionFinalizeAction::Copy, window, cx);
                        },
                    ));
            }
            bar
        });
        let annotation_stack = layout.stack_pos.map(|(sx, sy)| {
            let can_undo = self.session.can_undo();
            let can_redo = self.session.can_redo();
            let mut tool_buttons = Vec::with_capacity(OverlayTool::ALL.len());
            for tool in OverlayTool::ALL {
                let checked = selected_tool == tool;
                tool_buttons.push(
                    Self::icon_button(
                        tool.id().to_string(),
                        tool.icon(),
                        tool.label(),
                        metrics.button,
                        checked,
                        true,
                        cx,
                        move |this, _, _, cx| {
                            this.select_tool(tool, cx);
                        },
                    )
                    .into_any_element(),
                );
            }
            let mut ann_row = div()
                .flex()
                .flex_row()
                .items_center()
                .w(px(layout.annotation_w))
                .h(px(layout.annotation_h))
                .rounded_md()
                .bg(breeze_toolbar_bg())
                .border_1()
                .border_color(breeze_toolbar_border())
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
            ann_row = if compact {
                ann_row.px_1().gap_0p5()
            } else {
                ann_row.px_1p5().gap_1()
            };
            ann_row = ann_row
                .child(Self::icon_button(
                    "region-undo".to_string(),
                    OverlayIcon::Undo,
                    "Desfazer (Ctrl+Z)",
                    metrics.button,
                    false,
                    can_undo,
                    cx,
                    Self::on_undo_click,
                ))
                .child(Self::icon_button(
                    "region-redo".to_string(),
                    OverlayIcon::Redo,
                    "Refazer (Ctrl+Shift+Z)",
                    metrics.button,
                    false,
                    can_redo,
                    cx,
                    Self::on_redo_click,
                ))
                .child(
                    div()
                        .w(px(1.0))
                        .h(px(if compact { 12.0 } else { 18.0 }))
                        .bg(breeze_toolbar_border()),
                )
                .children(tool_buttons);
            let options_el = if layout.options_kind == ToolOptions::None {
                None
            } else {
                Some(Self::options_panel(
                    layout.options_kind,
                    &metrics,
                    color_index,
                    stroke_width_value,
                    strength_value,
                    marker_value,
                    cx,
                ))
            };
            let stack_width = layout.annotation_w.max(layout.options_w);
            let mut stack = div()
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(stack_width))
                .flex()
                .flex_col()
                .items_center()
                .gap_0p5();
            if layout.stack_options_above {
                if let Some(options) = options_el {
                    stack = stack.child(options);
                }
                stack = stack.child(ann_row);
            } else {
                stack = stack.child(ann_row);
                if let Some(options) = options_el {
                    stack = stack.child(options);
                }
            }
            stack
        });
        div()
            .id("region-overlay")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .track_focus(&self.focus_handle)
            .cursor(self.cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_right_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                img(ImageSource::Render(render_image))
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let Some((left, top, width, height)) =
                            selection.and_then(|rect| selection_to_local(rect, slice, bounds))
                        else {
                            paint_quad(window, bounds, mask_color, px(0.0), rgba(0x00000000));
                            return;
                        };
                        let left = left.max(bounds.origin.x.as_f32() as f64);
                        let top = top.max(bounds.origin.y.as_f32() as f64);
                        let right = (left + width).min(bounds.right().as_f32() as f64);
                        let bottom = (top + height).min(bounds.bottom().as_f32() as f64);
                        let origin_x = bounds.origin.x.as_f32() as f64;
                        let origin_y = bounds.origin.y.as_f32() as f64;
                        let win_w = bounds.size.width.as_f32() as f64;
                        let win_h = bounds.size.height.as_f32() as f64;
                        if top > origin_y {
                            paint_quad(
                                window,
                                Bounds::new(
                                    point(px(origin_x as f32), px(origin_y as f32)),
                                    size(px(win_w as f32), px((top - origin_y) as f32)),
                                ),
                                mask_color,
                                px(0.0),
                                rgba(0x00000000),
                            );
                        }
                        if bottom < origin_y + win_h {
                            paint_quad(
                                window,
                                Bounds::new(
                                    point(px(origin_x as f32), px(bottom as f32)),
                                    size(
                                        px(win_w as f32),
                                        px(((origin_y + win_h) - bottom) as f32),
                                    ),
                                ),
                                mask_color,
                                px(0.0),
                                rgba(0x00000000),
                            );
                        }
                        if left > origin_x {
                            paint_quad(
                                window,
                                Bounds::new(
                                    point(px(origin_x as f32), px(top as f32)),
                                    size(px((left - origin_x) as f32), px((bottom - top) as f32)),
                                ),
                                mask_color,
                                px(0.0),
                                rgba(0x00000000),
                            );
                        }
                        if right < origin_x + win_w {
                            paint_quad(
                                window,
                                Bounds::new(
                                    point(px(right as f32), px(top as f32)),
                                    size(
                                        px(((origin_x + win_w) - right) as f32),
                                        px((bottom - top) as f32),
                                    ),
                                ),
                                mask_color,
                                px(0.0),
                                rgba(0x00000000),
                            );
                        }
                        let rect_bounds = Bounds::new(
                            point(px(left as f32), px(top as f32)),
                            size(px((right - left) as f32), px((bottom - top) as f32)),
                        );
                        paint_quad(
                            window,
                            rect_bounds,
                            rgba(0x00000000),
                            px(1.0),
                            selection_border_color,
                        );
                        if show_handles
                            && !state_dragging
                            && let Some(selection) = selection
                        {
                            for (handle, _) in Handle::ALL {
                                let (hx, hy) = handle.position(selection);
                                let Some((lx, ly)) = frame_point_to_local((hx, hy), slice, bounds)
                                else {
                                    continue;
                                };
                                let handle_size = 10.0;
                                let handle_bounds = Bounds::new(
                                    point(
                                        px(lx as f32 - handle_size / 2.0),
                                        px(ly as f32 - handle_size / 2.0),
                                    ),
                                    size(px(handle_size), px(handle_size)),
                                );
                                window.paint_quad(quad(
                                    handle_bounds,
                                    px(3.0),
                                    rgb(BREEZE_HIGHLIGHT),
                                    px(0.0),
                                    rgba(0x00000000),
                                    BorderStyle::Solid,
                                ));
                            }
                        }
                        if dragging_create
                            && let Some(pointer) = pointer_frame
                            && let Some((px_x, px_y)) = frame_point_to_local(pointer, slice, bounds)
                        {
                            let guide = rgba(0xfcfcfc59);
                            paint_quad(
                                window,
                                Bounds::new(
                                    point(px(px_x as f32), px(origin_y as f32)),
                                    size(px(1.0), px(win_h as f32)),
                                ),
                                guide,
                                px(0.0),
                                rgba(0x00000000),
                            );
                            paint_quad(
                                window,
                                Bounds::new(
                                    point(px(origin_x as f32), px(px_y as f32)),
                                    size(px(win_w as f32), px(1.0)),
                                ),
                                guide,
                                px(0.0),
                                rgba(0x00000000),
                            );
                        }
                        if let Some(preview) = annotation_preview {
                            paint_annotation_preview(window, bounds, slice, &preview);
                        }
                    },
                )
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size_full(),
            )
            .children(help_pill)
            .children(finalizer)
            .children(annotation_stack)
            .children(drag_label)
    }
}

#[derive(Debug, Clone)]
struct ProbePlan {
    select: Option<FrameRect>,
    cancel: bool,
    hold_ms: u64,
}

fn parse_probe_rect(raw: &str) -> Option<FrameRect> {
    let values: Vec<f64> = raw
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if values.len() != 4 || values[2] <= 0.0 || values[3] <= 0.0 {
        return None;
    }
    Some(FrameRect::new(values[0], values[1], values[2], values[3]))
}

fn probe_plan(spec: &OverlaySpec, session: &OverlaySession) -> Option<ProbePlan> {
    let cancel = std::env::var_os("SPECRUST_REGION_PROBE_CANCEL").is_some();
    let raw_select = std::env::var("SPECRUST_REGION_PROBE_SELECT").ok();
    if !cancel && raw_select.is_none() {
        return None;
    }
    let select = raw_select
        .as_deref()
        .and_then(parse_probe_rect)
        .and_then(|rect| rect.clamped(spec.slice));
    if cancel {
        if !session.claim_probe() {
            return None;
        }
        return Some(ProbePlan {
            select: None,
            cancel: true,
            hold_ms: 0,
        });
    }
    let select = select?;
    if !spec.slice.contains_rect(select) && !spec.slice.contains_point(select.center()) {
        return None;
    }
    if !session.claim_probe() {
        return None;
    }
    let hold_ms = std::env::var("SPECRUST_REGION_PROBE_HOLD_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    Some(ProbePlan {
        select: Some(select),
        cancel: false,
        hold_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use specrust_capture::composition::SubGeometry;

    fn bounds() -> FrameRect {
        FrameRect::new(0.0, 0.0, 1000.0, 600.0)
    }

    #[test]
    fn drag_creates_clamped_selection() {
        let mut state = SelectionState::new(None);
        assert!(!state.on_mouse_down((100.0, 80.0), bounds(), 10.0, false));
        assert!(state.on_mouse_move((300.0, 200.0), bounds(), 10.0));
        let selection = state.selection().unwrap();
        assert_eq!(selection, FrameRect::new(100.0, 80.0, 200.0, 120.0));
        assert!(state.on_mouse_up((300.0, 200.0), bounds(), false).is_none());
        assert_eq!(state.selection(), Some(selection));
    }

    #[test]
    fn release_to_capture_confirms_only_new_creation() {
        let mut state = SelectionState::new(None);
        state.on_mouse_down((10.0, 20.0), bounds(), 10.0, false);
        state.on_mouse_move((210.0, 140.0), bounds(), 10.0);
        let confirmed = state.on_mouse_up((210.0, 140.0), bounds(), true).unwrap();
        assert_eq!(confirmed, FrameRect::new(10.0, 20.0, 200.0, 120.0));

        let mut state = SelectionState::new(Some(FrameRect::new(50.0, 50.0, 100.0, 80.0)));
        state.on_mouse_down((80.0, 80.0), bounds(), 10.0, false);
        state.on_mouse_move((120.0, 90.0), bounds(), 10.0);
        assert!(state.on_mouse_up((120.0, 90.0), bounds(), true).is_none());
        assert_eq!(
            state.selection(),
            Some(FrameRect::new(90.0, 60.0, 100.0, 80.0))
        );
    }

    #[test]
    fn click_without_drag_restores_previous_selection() {
        let previous = FrameRect::new(50.0, 50.0, 100.0, 80.0);
        let mut state = SelectionState::new(Some(previous));
        state.on_mouse_down((500.0, 500.0), bounds(), 10.0, false);
        state.on_mouse_up((500.0, 500.0), bounds(), true);
        assert_eq!(state.selection(), Some(previous));
    }

    #[test]
    fn double_click_confirms_selection() {
        let mut state = SelectionState::new(Some(FrameRect::new(10.0, 10.0, 50.0, 50.0)));
        assert!(state.on_mouse_down((20.0, 20.0), bounds(), 10.0, true));
    }

    #[test]
    fn handles_resize_and_move_stay_clamped() {
        let mut state = SelectionState::new(Some(FrameRect::new(100.0, 100.0, 200.0, 100.0)));
        let handle = Handle::BottomRight.position(state.selection().unwrap());
        assert!(!state.on_mouse_down(handle, bounds(), 12.0, false));
        state.on_mouse_move((900.0, 700.0), bounds(), 12.0);
        let resized = state.selection().unwrap();
        assert_eq!(resized, FrameRect::new(100.0, 100.0, 800.0, 500.0));
        state.on_mouse_up((900.0, 700.0), bounds(), false);
        assert!(state.move_by(1000.0, 1000.0, bounds()));
        assert_eq!(
            state.selection(),
            Some(FrameRect::new(200.0, 100.0, 800.0, 500.0))
        );
    }

    #[test]
    fn arrow_nudge_and_probe_parse() {
        let mut state = SelectionState::new(Some(FrameRect::new(100.0, 100.0, 50.0, 40.0)));
        assert!(state.move_by(-10.0, 0.0, bounds()));
        assert_eq!(state.selection().unwrap().x, 90.0);
        assert!(state.resize_by(10.0, 20.0, bounds()));
        assert_eq!(state.selection().unwrap().width, 60.0);
        assert_eq!(state.selection().unwrap().height, 60.0);
        assert_eq!(
            parse_probe_rect("100,50,200,120"),
            Some(FrameRect::new(100.0, 50.0, 200.0, 120.0))
        );
        assert_eq!(parse_probe_rect("100,50,0,120"), None);
        assert_eq!(parse_probe_rect("a,b,c,d"), None);
    }

    #[test]
    fn screen_slice_maps_workspace_frame_pixels() {
        let frame = CaptureFrame {
            rgba: Vec::new(),
            width: 960,
            height: 300,
            scale: 1.5,
            title: String::new(),
            backend: "kwin",
            logical_x: 0.0,
            logical_y: 0.0,
            screen: None,
            sub_geometries: vec![
                SubGeometry {
                    x: 0.0,
                    y: 0.0,
                    width: 320.0,
                    height: 200.0,
                    dpr: 1.5,
                },
                SubGeometry {
                    x: 320.0,
                    y: 0.0,
                    width: 320.0,
                    height: 200.0,
                    dpr: 1.5,
                },
            ],
        };
        let right = ScreenInfo {
            name: "Virtual-1".into(),
            raw_x: 320.0,
            raw_y: 0.0,
            width: 320.0,
            height: 200.0,
            dpr: 1.5,
        };
        assert_eq!(
            slice_for_screen(&frame, &right),
            Some(FrameRect::new(480.0, 0.0, 480.0, 300.0))
        );
    }

    #[test]
    fn annotation_session_commits_and_undoes() {
        let initial = vec![0u8; 4 * 4 * 4];
        let session = OverlaySession::new(4, 4, initial.clone());
        assert_eq!(session.revision(), 0);
        let mut after = initial.clone();
        after[(4 + 2) * 4] = 255;
        session.push_undo(initial.clone(), after.clone());
        assert_eq!(session.revision(), 1);
        assert!(session.can_undo());
        assert!(!session.can_redo());
        assert_eq!(session.annotated_rgba(), after);
        assert!(session.undo_annotation());
        assert_eq!(session.revision(), 2);
        assert_eq!(session.annotated_rgba(), initial);
        assert!(session.can_redo());
        assert!(session.redo_annotation());
        assert_eq!(session.revision(), 3);
        assert_eq!(session.annotated_rgba(), after);
        assert!(session.undo_annotation());
        assert!(!session.undo_annotation());
        assert!(session.redo_annotation());
    }

    #[test]
    fn tool_style_defaults_and_text_sizes() {
        let session = OverlaySession::new(2, 2, vec![0u8; 16]);
        assert_eq!(session.tool(), OverlayTool::None);
        assert_eq!(session.stroke_width(), 4.0);
        assert_eq!(session.strength_value(), 5);
        assert_eq!(session.blur_radius(), 8);
        assert_eq!(session.pixelate_block(), 12);
        assert_eq!(session.peek_marker(), 1);
        assert_eq!(
            session.annotation_color(),
            [255, 59, 48, 255],
            "cor padrão vermelha opaca"
        );
        session.set_tool(OverlayTool::Highlighter);
        session.set_color_index(2);
        for _ in 0..4 {
            session.adjust_stroke_width(1);
        }
        assert_eq!(session.stroke_width(), 8.0);
        assert_eq!(session.annotation_color(), [255, 235, 59, 120]);
        assert_eq!(session.annotation_stroke(), 32.0);
        assert_eq!(session.tool().options_kind(), ToolOptions::Stroke);
        session.set_tool(OverlayTool::Blur);
        assert_eq!(session.tool().options_kind(), ToolOptions::Effect);
        assert_eq!(session.adjust_strength(2), 7);
        assert_eq!(session.blur_radius(), 10);
        assert_eq!(session.pixelate_block(), 16);
        session.set_tool(OverlayTool::Text);
        assert_eq!(session.tool().options_kind(), ToolOptions::Text);
        assert_eq!(session.annotation_stroke(), 8.0);
        assert_eq!(session.annotation_text_size(), 56.0);
        for _ in 0..100 {
            session.adjust_stroke_width(1);
        }
        assert_eq!(session.stroke_width(), 32.0);
        session.set_color_index(99);
        assert_eq!(session.color_index(), TOOL_COLORS.len() - 1);
        session.set_tool(OverlayTool::Number);
        assert_eq!(session.tool().options_kind(), ToolOptions::Number);
        assert_eq!(session.adjust_marker(2), 3);
        assert_eq!(session.next_marker(), 3);
        assert_eq!(session.peek_marker(), 4);
    }

    #[test]
    fn overlay_layout_follows_spectacle_placement() {
        let normal = OverlayMetrics::new(false);
        let selection = Some((400.0, 220.0, 500.0, 300.0));
        let layout = layout_overlays(
            1366.0,
            768.0,
            selection,
            true,
            true,
            false,
            ToolOptions::Stroke,
            &normal,
        );
        let (fx, fy) = layout.finalizer_pos.expect("barra finalizadora");
        assert!(fy > 520.0, "finalizador abaixo da seleção: {fy}");
        assert!((fx + layout.finalizer_w / 2.0 - 650.0).abs() < 1.0);
        let (_, sy) = layout.stack_pos.expect("barra de anotações");
        assert!(sy + layout.annotation_h + layout.options_h < 220.0);
        assert!(layout.stack_options_above);

        let compact = OverlayMetrics::new(true);
        let layout = layout_overlays(
            320.0,
            200.0,
            Some((66.7, 33.3, 133.3, 80.0)),
            true,
            true,
            false,
            ToolOptions::Stroke,
            &compact,
        );
        let (_, fy) = layout.finalizer_pos.expect("finalizador compacto");
        let (_, sy) = layout.stack_pos.expect("anotações compacto");
        assert!(fy > 113.3);
        assert!(sy > fy + layout.finalizer_h);
        assert!(sy + layout.annotation_h + layout.options_h + 2.0 <= 196.0);
        assert!(!layout.stack_options_above);
    }

    #[test]
    fn selection_canvas_clips_annotations_to_selection() {
        let mut annotated = vec![0u8; 20 * 10 * 4];
        let selection = FrameRect::new(5.0, 2.0, 6.0, 4.0);
        let mut canvas = SelectionCanvas::extract(&annotated, 20, 10, selection).unwrap();
        assert_eq!((canvas.origin_x, canvas.origin_y), (5, 2));
        assert_eq!((canvas.width, canvas.height), (6, 4));
        annotate::draw_rectangle(
            &mut canvas.pixels,
            canvas.width,
            canvas.height,
            (1.0, 1.0),
            (5.0, 3.0),
            [255, 0, 0, 255],
            2.0,
        );
        assert!(canvas.pixels.chunks(4).any(|pixel| pixel[3] > 0));
        assert!(canvas.paste_into(&mut annotated, 20, 10));
        let pixel = |x: u32, y: u32| {
            let start = ((y * 20 + x) * 4) as usize;
            [
                annotated[start],
                annotated[start + 1],
                annotated[start + 2],
                annotated[start + 3],
            ]
        };
        let inside_changed = (5..11)
            .flat_map(|x| (2..6).map(move |y| (x, y)))
            .filter(|(x, y)| pixel(*x, *y)[3] > 0)
            .count();
        assert!(inside_changed > 0);
        for y in 0..10 {
            for x in 0..20 {
                if !(5..11).contains(&x) || !(2..6).contains(&y) {
                    assert_eq!(pixel(x, y), [0, 0, 0, 0], "fora da seleção intacto");
                }
            }
        }
    }
}
