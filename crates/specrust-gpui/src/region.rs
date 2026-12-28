//! Seletor visual de região (estilo Spectacle): overlay em tela cheia com a
//! captura congelada, máscara ao redor da seleção, alças de redimensionamento,
//! arraste para criar/mover/redimensionar, Enter/duplo clique para confirmar e
//! Esc/botão direito para cancelar.
//!
//! A geometria da seleção é mantida em pixels do quadro completo (o mesmo
//! espaço de `CaptureFrame::rgba`), independente do DPR e do número de saídas.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, BorderStyle, Bounds, Context, CursorStyle, DisplayId, Entity, FocusHandle,
    ImageSource, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, PlatformDisplay, Point, Render, RenderImage,
    Styled, StyledImage, Window, WindowBounds, WindowDecorations, WindowKind, WindowOptions,
    canvas, div, img, point, prelude::*, px, quad, rgb, rgba, size,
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

/// Resultado da seleção de região entregue ao app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RegionOutcome {
    Selected(FrameRect),
    Cancelled,
}

/// Estado compartilhado entre todas as janelas do overlay de uma captura.
#[derive(Clone, Default)]
pub struct OverlaySession {
    finished: Rc<Cell<bool>>,
    windows: Rc<RefCell<Vec<AnyWindowHandle>>>,
    probe_claimed: Rc<Cell<bool>>,
    selection: Rc<RefCell<Option<FrameRect>>>,
}

impl OverlaySession {
    pub fn new() -> Self {
        Self::default()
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

    pub fn register_window(&self, handle: AnyWindowHandle) {
        self.windows.borrow_mut().push(handle);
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

    fn update_cursor(&mut self) {
        self.cursor = self.state.cursor().gpui();
    }

    fn sync_selection(&self) {
        self.session.set_selection(self.state.selection());
    }

    fn confirm_selection(&self) -> Option<FrameRect> {
        self.state.selection().or_else(|| self.session.selection())
    }

    fn finish(
        &mut self,
        selection: Option<FrameRect>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.is_finished() {
            return;
        }
        self.session.mark_finished();
        let outcome = match selection {
            Some(rect) => RegionOutcome::Selected(rect),
            None => RegionOutcome::Cancelled,
        };
        match outcome {
            RegionOutcome::Selected(rect) => eprintln!(
                "SPECRUST_REGION_CONFIRMED x={:.2} y={:.2} width={:.2} height={:.2}",
                rect.x, rect.y, rect.width, rect.height
            ),
            RegionOutcome::Cancelled => eprintln!("SPECRUST_REGION_CANCELLED"),
        }
        self.main_app.update(cx, |app, cx| {
            app.finish_region_selection(outcome, cx);
        });
        window.remove_window();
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
        let tolerance = self.tolerance(window);
        let changed = self.state.on_mouse_move(point, self.spec.slice, tolerance);
        if changed {
            self.sync_selection();
        }
        self.state.update_hover(point, tolerance);
        self.pointer_frame = Some(point);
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
        if let Some(selection) =
            self.state
                .on_mouse_up(point, self.spec.slice, self.config.release_to_capture)
        {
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
        match key {
            "escape" => {
                if !event.is_held {
                    self.finish(None, window, cx);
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

impl Render for RegionOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selection = self.state.selection();
        let slice = self.spec.slice;
        let light_mask = self.config.light_mask;
        let dragging_create = self.state.dragging_create();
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
        let bounds = Bounds::new(point(px(0.0), px(0.0)), viewport);
        let local_selection = selection.and_then(|rect| selection_to_local(rect, slice, bounds));
        let hint = if self.config.release_to_capture {
            "Clique e arraste para capturar a região  •  Esc cancela"
        } else if selection.is_some() {
            "Arraste para mover  •  Use as alças para ajustar  •  Enter ou duplo clique captura  •  Esc cancela"
        } else {
            "Clique e arraste para selecionar a região  •  Esc cancela"
        };
        let label = local_selection.map(|(left, top, width, height)| {
            let (l, t, _, h) = (left as f32, top as f32, width as f32, height as f32);
            let dims = selection.map(|rect| {
                let crop_w = rect.width.round().max(1.0) as u32;
                let crop_h = rect.height.round().max(1.0) as u32;
                (crop_w, crop_h)
            });
            let text = dims
                .map(|(w, h)| format!("{w} × {h} px"))
                .unwrap_or_default();
            let clamp_left = l.clamp(8.0, (bounds.size.width.as_f32() - 120.0).max(8.0));
            let label_top = if t >= 34.0 {
                t - 30.0
            } else {
                (t + h + 8.0).min(bounds.size.height.as_f32() - 30.0)
            };
            div()
                .absolute()
                .left(px(clamp_left))
                .top(px(label_top.max(8.0)))
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgba(0x101317e6))
                .text_xs()
                .text_color(rgb(0xffffff))
                .child(text)
        });
        let mask_color = if light_mask {
            rgba(0xf2f2f2a6)
        } else {
            rgba(0x00000099)
        };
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
                img(ImageSource::Render(self.spec.render.clone()))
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
                            px(2.0),
                            rgb(0x3daee9),
                        );
                        if let Some(selection) = selection {
                            for (handle, _) in Handle::ALL {
                                let (hx, hy) = handle.position(selection);
                                let Some((lx, ly)) = frame_point_to_local((hx, hy), slice, bounds)
                                else {
                                    continue;
                                };
                                let handle_bounds = Bounds::new(
                                    point(px(lx as f32 - 4.0), px(ly as f32 - 4.0)),
                                    size(px(8.0), px(8.0)),
                                );
                                paint_quad(
                                    window,
                                    handle_bounds,
                                    rgb(0xffffff),
                                    px(1.5),
                                    rgb(0x1d4ed8),
                                );
                            }
                        }
                        if dragging_create
                            && let Some(pointer) = pointer_frame
                            && let Some((px_x, px_y)) = frame_point_to_local(pointer, slice, bounds)
                        {
                            let guide = rgba(0xffffff66);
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
                    },
                )
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size_full(),
            )
            .children(label)
            .child(
                div()
                    .absolute()
                    .bottom(px(24.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .flex_row()
                    .justify_center()
                    .items_center()
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgba(0x0b0d12e6))
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgb(0xffffff))
                            .child(hint),
                    ),
            )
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
}
