//! XCB/X11 image capture backend (port of ImagePlatformXcb.cpp semantics).
//! Pure Rust with x11rb, no unsafe code.
#![forbid(unsafe_code)]
#![allow(clippy::collapsible_if)] // verificacoes aninhadas de propriedades X11 ficam mais legiveis

use std::sync::Mutex;

use spectacle_capture::orchestration::{GrabModeSet, ShutterModes};
use spectacle_capture::{
    CaptureArea, CaptureBackend, CaptureError, CaptureOptions, CapturedImage, InteractiveKind,
    PixelFormat,
};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as RandrConnectionExt;
use x11rb::protocol::xfixes::ConnectionExt as XfixesConnectionExt;
use x11rb::protocol::xproto::{
    Allow, Atom, AtomEnum, ConnectionExt as XprotoConnectionExt, Cursor, Drawable, EventMask, Font,
    GrabMode, GrabStatus, ImageFormat, Window,
};
use x11rb::rust_connection::RustConnection;

const NET_ACTIVE_WINDOW: &str = "_NET_ACTIVE_WINDOW";
const NET_FRAME_EXTENTS: &str = "_NET_FRAME_EXTENTS";
const NET_WM_NAME: &str = "_NET_WM_NAME";
const WM_STATE: &str = "WM_STATE";
const WM_TRANSIENT_FOR: &str = "WM_TRANSIENT_FOR";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorRect {
    pub name: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl MonitorRect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x
            && y >= self.y
            && x < self.x + self.width as i32
            && y < self.y + self.height as i32
    }
}

/// XFixes cursor image: 32-bit ARGB premultiplied pixels (0xAARRGGBB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorImage {
    pub width: u16,
    pub height: u16,
    pub xhot: u16,
    pub yhot: u16,
    pub pixels: Vec<u32>,
}

/// Selection of a monitor containing a point; falls back to the first monitor.
pub fn monitor_at_point(monitors: &[MonitorRect], x: i32, y: i32) -> Option<&MonitorRect> {
    monitors
        .iter()
        .find(|m| m.contains(x, y))
        .or_else(|| monitors.first())
}

/// Compute the frame rectangle from window client geometry and EWMH frame extents
/// (`[left, right, top, bottom]`), matching KWindowInfo frameGeometry for the
/// common EWMH case.
pub fn frame_geometry(
    client_x: i32,
    client_y: i32,
    width: u32,
    height: u32,
    extents: Option<[u32; 4]>,
) -> (i32, i32, u32, u32) {
    match extents {
        Some([left, right, top, bottom]) => (
            client_x - left as i32,
            client_y - top as i32,
            width.saturating_add(left).saturating_add(right),
            height.saturating_add(top).saturating_add(bottom),
        ),
        None => (client_x, client_y, width, height),
    }
}

/// Blending of a premultiplied ARGB cursor over an opaque RGBA image.
/// `origin` is the global root coordinate of the image top-left; `cursor_pos`
/// is the root pointer position; the hot spot is subtracted from the cursor.
pub fn blend_cursor_rgba(
    dst: &mut [u8],
    width: u32,
    height: u32,
    origin: (i32, i32),
    cursor_pos: (i32, i32),
    cursor: &CursorImage,
) {
    if cursor.width == 0 || cursor.height == 0 {
        return;
    }
    let cw = cursor.width as i32;
    let ch = cursor.height as i32;
    let start_x = cursor_pos.0 - cursor.xhot as i32 - origin.0;
    let start_y = cursor_pos.1 - cursor.yhot as i32 - origin.1;
    for cy in 0..ch {
        let dy = start_y + cy;
        if dy < 0 || dy >= height as i32 {
            continue;
        }
        for cx in 0..cw {
            let dx = start_x + cx;
            if dx < 0 || dx >= width as i32 {
                continue;
            }
            let idx = cy as usize * cw as usize + cx as usize;
            let Some(&argb) = cursor.pixels.get(idx) else {
                continue;
            };
            let a = (argb >> 24) & 0xff;
            if a == 0 {
                continue;
            }
            let sr = (argb >> 16) & 0xff;
            let sg = (argb >> 8) & 0xff;
            let sb = argb & 0xff;
            let di = (dy as usize * width as usize + dx as usize) * 4;
            if di + 3 >= dst.len() {
                continue;
            }
            // Source is premultiplied over the opaque destination.
            let inv = 255 - a;
            let blend =
                |src: u32, d: u8| -> u8 { (src + (d as u32 * inv + 127) / 255).min(255) as u8 };
            dst[di] = blend(sr, dst[di]);
            dst[di + 1] = blend(sg, dst[di + 1]);
            dst[di + 2] = blend(sb, dst[di + 2]);
            dst[di + 3] = 255;
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Convert X11 ZPixmap data (depth 24/32 BGRX, 16-bit RGB565 or 8-bit gray) to
/// tightly packed RGBA8. Handles scanline padding from the pixmap format.
pub fn x11_data_to_rgba(
    data: &[u8],
    width: usize,
    height: usize,
    depth: u8,
    bits_per_pixel: u8,
    scanline_pad_bits: u8,
) -> Result<Vec<u8>, CaptureError> {
    if width == 0 || height == 0 {
        return Err(CaptureError::InvalidMetadata("dimensoes X11 vazias".into()));
    }
    let bpp = bits_per_pixel as usize;
    if bpp == 0 {
        return Err(CaptureError::UnsupportedFormat(depth as u32));
    }
    let pad_bits = if scanline_pad_bits == 0 {
        bpp
    } else {
        scanline_pad_bits as usize
    };
    // CAP-25: profundidade 1 (MonoLSB empacotado em bits).
    if bpp == 1 {
        if depth != 1 {
            return Err(CaptureError::UnsupportedFormat(depth as u32));
        }
        let row_bits = width;
        let stride = row_bits.div_ceil(pad_bits) * pad_bits / 8;
        let needed = stride * height;
        if data.len() < needed {
            return Err(CaptureError::InvalidPixelBuffer(format!(
                "buffer X11 1-bit tem {} bytes, esperado >= {}",
                data.len(),
                needed
            )));
        }
        let mut out = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let row = &data[y * stride..y * stride + stride];
            for x in 0..width {
                // QImage::Format_MonoLSB do upstream: color0=branco, color1=preto.
                let bit = (row[x / 8] >> (x % 8)) & 1;
                let value = if bit == 0 { 255 } else { 0 };
                out.extend_from_slice(&[value, value, value, 255]);
            }
        }
        return Ok(out);
    }
    if !bpp.is_multiple_of(8) {
        return Err(CaptureError::UnsupportedFormat(depth as u32));
    }
    let bytes_pp = bpp / 8;
    let row_bits = width * bpp;
    let stride_bits = row_bits.div_ceil(pad_bits) * pad_bits;
    let stride = stride_bits / 8;
    let needed = stride * height;
    if data.len() < needed {
        return Err(CaptureError::InvalidPixelBuffer(format!(
            "buffer X11 tem {} bytes, esperado >= {}",
            data.len(),
            needed
        )));
    }
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let row = &data[y * stride..y * stride + width * bytes_pp];
        match (depth, bpp) {
            (30, 32) => {
                // CAP-25: RGB30 (10-bit por canal em 32bpp, little-endian;
                // máscaras padrão R=0x3ff00000 G=0x000ffc00 B=0x000003ff).
                for px in row.as_chunks::<4>().0 {
                    let v = u32::from_le_bytes(*px);
                    let r10 = (v >> 20) & 0x3ff;
                    let g10 = (v >> 10) & 0x3ff;
                    let b10 = v & 0x3ff;
                    let to8 = |c: u32| -> u8 { ((c * 255 + 511) / 1023) as u8 };
                    out.extend_from_slice(&[to8(r10), to8(g10), to8(b10), 255]);
                }
            }
            (24 | 32, 32) => {
                for px in row.as_chunks::<4>().0 {
                    // ZPixmap truecolor little-endian: B,G,R,X.
                    out.extend_from_slice(&[px[2], px[1], px[0], 255]);
                }
            }
            (16, 16) => {
                for px in row.as_chunks::<2>().0 {
                    let v = u16::from_le_bytes(*px);
                    let r5 = ((v >> 11) & 0x1f) as u8;
                    let g6 = ((v >> 5) & 0x3f) as u8;
                    let b5 = (v & 0x1f) as u8;
                    let r = (r5 << 3) | (r5 >> 2);
                    let g = (g6 << 2) | (g6 >> 4);
                    let b = (b5 << 3) | (b5 >> 2);
                    out.extend_from_slice(&[r, g, b, 255]);
                }
            }
            (8, 8) => {
                for &v in row {
                    out.extend_from_slice(&[v, v, v, 255]);
                }
            }
            _ => return Err(CaptureError::UnsupportedFormat(depth as u32)),
        }
    }
    Ok(out)
}

fn rgba_image(
    data: Vec<u8>,
    width: u32,
    height: u32,
    caption: Option<String>,
) -> Result<CapturedImage, CaptureError> {
    let image = CapturedImage {
        data,
        width,
        height,
        stride: width * 4,
        format: PixelFormat::Rgba8888,
        scale: 1.0,
        capture_type: Some("raw".into()),
        screen: None,
        caption,
        logical_x: 0.0,
        logical_y: 0.0,
        sub_geometries: Vec::new(),
    };
    image.validate()?;
    Ok(image)
}

/// X11/XCB capture backend (works on X11 and XWayland sessions).
pub struct XcbBackend {
    conn: Mutex<RustConnection>,
    root: Window,
    root_geometry: (i32, i32, u32, u32),
    monitors: Vec<MonitorRect>,
}

impl XcbBackend {
    pub fn connect() -> Result<Self, CaptureError> {
        let (conn, screen_num) = x11rb::connect(None)
            .map_err(|e| CaptureError::BackendUnavailable(format!("X11 indisponivel: {e}")))?;
        Self::from_connection(conn, screen_num)
    }

    pub fn from_connection(conn: RustConnection, screen_num: usize) -> Result<Self, CaptureError> {
        let root = conn
            .setup()
            .roots
            .get(screen_num)
            .map(|s| s.root)
            .ok_or_else(|| CaptureError::BackendUnavailable("screen X11 invalida".to_string()))?;
        let geo = conn
            .get_geometry(root)
            .map_err(dbus_to_io)?
            .reply()
            .map_err(dbus_to_io)?;
        let root_geometry = (
            geo.x as i32,
            geo.y as i32,
            geo.width as u32,
            geo.height as u32,
        );
        // CAP-22: negocia XFixes antes de GetCursorImage (Xvfb/Xorg exigem).
        let _ = conn
            .xfixes_query_version(5, 0)
            .ok()
            .and_then(|cookie| cookie.reply().ok());
        let monitors = query_monitors(&conn, root, root_geometry);
        Ok(Self {
            conn: Mutex::new(conn),
            root,
            root_geometry,
            monitors,
        })
    }

    /// ImagePlatformXcb::updateSupportedGrabModes: CurrentScreen only with >1 monitor.
    pub fn supported_grab_modes(&self) -> GrabModeSet {
        GrabModeSet::xcb(self.monitors.len())
    }

    pub fn supported_shutter_modes(&self) -> ShutterModes {
        ShutterModes::xcb()
    }

    pub fn monitors(&self) -> &[MonitorRect] {
        &self.monitors
    }

    fn with_conn<T>(
        &self,
        f: impl FnOnce(&RustConnection) -> Result<T, CaptureError>,
    ) -> Result<T, CaptureError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::Io("lock XCB envenenado".into()))?;
        f(&conn)
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_root_region(
        &self,
        conn: &RustConnection,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        options: &CaptureOptions,
        caption: Option<String>,
    ) -> Result<CapturedImage, CaptureError> {
        // Clip to root geometry (like getToplevelImage intersecting screen region).
        let (rx, ry, rw, rh) = self.root_geometry;
        let x0 = x.max(rx);
        let y0 = y.max(ry);
        let x1 = (x + width as i32).min(rx + rw as i32);
        let y1 = (y + height as i32).min(ry + rh as i32);
        if x1 <= x0 || y1 <= y0 {
            return Err(CaptureError::InvalidMetadata(format!(
                "regiao X11 fora da raiz: {x},{y} {width}x{height}"
            )));
        }
        let (cx, cy, cw, ch) = (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32);

        let reply = conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.root,
                cx as i16,
                cy as i16,
                cw as u16,
                ch as u16,
                u32::MAX,
            )
            .map_err(dbus_to_io)?
            .reply()
            .map_err(dbus_to_io)?;

        let (bpp, pad) = pixmap_format(conn, reply.depth);
        let mut rgba =
            x11_data_to_rgba(&reply.data, cw as usize, ch as usize, reply.depth, bpp, pad)?;

        if options.include_cursor {
            let cursor_pos = pointer_position(conn, self.root)?;
            let in_rect = cursor_pos.0 >= cx
                && cursor_pos.1 >= cy
                && cursor_pos.0 < cx + cw as i32
                && cursor_pos.1 < cy + ch as i32;
            if in_rect && let Some(cursor) = fetch_cursor(conn) {
                blend_cursor_rgba(&mut rgba, cw, ch, (cx, cy), cursor_pos, &cursor);
            }
        }
        rgba_image(rgba, cw, ch, caption)
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_drawable(
        &self,
        conn: &RustConnection,
        drawable: Drawable,
        width: u32,
        height: u32,
        options: &CaptureOptions,
        origin: (i32, i32),
        caption: Option<String>,
    ) -> Result<CapturedImage, CaptureError> {
        let reply = conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                drawable,
                0,
                0,
                width as u16,
                height as u16,
                u32::MAX,
            )
            .map_err(dbus_to_io)?
            .reply()
            .map_err(dbus_to_io)?;
        let (bpp, pad) = pixmap_format(conn, reply.depth);
        let mut rgba = x11_data_to_rgba(
            &reply.data,
            width as usize,
            height as usize,
            reply.depth,
            bpp,
            pad,
        )?;
        if options.include_cursor {
            let cursor_pos = pointer_position(conn, self.root)?;
            if cursor_pos.0 >= origin.0
                && cursor_pos.1 >= origin.1
                && cursor_pos.0 < origin.0 + width as i32
                && cursor_pos.1 < origin.1 + height as i32
                && let Some(cursor) = fetch_cursor(conn)
            {
                blend_cursor_rgba(&mut rgba, width, height, origin, cursor_pos, &cursor);
            }
        }
        rgba_image(rgba, width, height, caption)
    }

    /// Capture a specific window: without decorations grabs the window drawable
    /// (falling back to the root region); with decorations grabs the EWMH frame
    /// rectangle from the root (matches C++ grabApplicationWindow comments).
    pub fn capture_window(
        &self,
        window: u32,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.with_conn(|conn| {
            let geo = conn
                .get_geometry(window)
                .map_err(dbus_to_io)?
                .reply()
                .map_err(dbus_to_io)?;
            let translated = conn
                .translate_coordinates(window, self.root, 0, 0)
                .map_err(dbus_to_io)?
                .reply()
                .map_err(dbus_to_io)?;
            let client_x = translated.dst_x as i32;
            let client_y = translated.dst_y as i32;
            let width = geo.width as u32;
            let height = geo.height as u32;
            let caption = window_title(conn, window);

            if options.include_decorations {
                let extents = frame_extents(conn, window);
                let (fx, fy, fw, fh) = frame_geometry(client_x, client_y, width, height, extents);
                return self.capture_root_region(conn, fx, fy, fw, fh, options, caption);
            }

            match self.capture_drawable(
                conn,
                window,
                width,
                height,
                options,
                (client_x, client_y),
                caption.clone(),
            ) {
                Ok(image) => Ok(image),
                Err(_) => self
                    .capture_root_region(conn, client_x, client_y, width, height, options, caption),
            }
        })
    }

    pub fn active_window(&self) -> Result<u32, CaptureError> {
        self.with_conn(|conn| {
            let atom = intern_atom(conn, NET_ACTIVE_WINDOW)?;
            let reply = conn
                .get_property(false, self.root, atom, AtomEnum::WINDOW, 0, 1)
                .map_err(dbus_to_io)?
                .reply()
                .map_err(dbus_to_io)?;
            reply
                .value32()
                .and_then(|mut it| it.next())
                .filter(|&w| w != 0)
                .ok_or(CaptureError::CaptureFailed(
                    "nenhuma janela ativa (_NET_ACTIVE_WINDOW vazio)".into(),
                ))
        })
    }

    /// C++ getWindowUnderCursor: DFS from the pointer child looking for a window
    /// with WM_STATE set (toplevel client window), else the pointer child.
    pub fn window_under_cursor(&self) -> Result<u32, CaptureError> {
        self.with_conn(|conn| {
            let wm_state = intern_atom(conn, WM_STATE)?;
            let pointer = conn
                .query_pointer(self.root)
                .map_err(dbus_to_io)?
                .reply()
                .map_err(dbus_to_io)?;
            let pointer_child = pointer.child;
            if pointer_child == 0 {
                return Err(CaptureError::CaptureFailed(
                    "cursor X11 nao esta sobre uma janela".into(),
                ));
            }
            let mut stack = vec![pointer_child];
            while let Some(win) = stack.pop() {
                if win == 0 {
                    continue;
                }
                if let Ok(cookie) = conn.get_property(false, win, wm_state, AtomEnum::ANY, 0, 0) {
                    if let Ok(reply) = cookie.reply() {
                        if reply.type_ != 0 {
                            return Ok(win);
                        }
                    }
                }
                if let Ok(cookie) = conn.query_tree(win) {
                    if let Ok(tree) = cookie.reply() {
                        for child in tree.children.iter().rev() {
                            stack.push(*child);
                        }
                    }
                }
            }
            Ok(pointer_child)
        })
    }

    /// C++ grabTransientWithParent: junta a cadeia WM_TRANSIENT_FOR da janela
    /// sob o cursor + demais transient children presentes na stacking order da
    /// raiz, recorta a região unida (pixels fora ficam transparentes), aplica
    /// sombra suave (margem 40, blur ~20) e cursor XFixes opcionais.
    pub fn capture_transient_with_parent(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let start = self.window_under_cursor()?;
        let rects = self.with_conn(|conn| {
            let mut rects: Vec<(i32, i32, u32, u32)> = Vec::new();
            let mut included: Vec<u32> = Vec::new();
            let mut current = Some(start);
            let mut guard = 0;
            while let Some(win) = current {
                if win == 0 || guard > 32 {
                    break;
                }
                guard += 1;
                included.push(win);
                let info =
                    window_rect_and_parent(conn, self.root, win, options.include_decorations);
                if let Some(rect) = info.rect
                    && rect != (0, 0, 1, 1)
                {
                    rects.push(rect);
                }
                current = info.parent;
            }
            // C++ percorre KX11Extras::stackingOrder() incluindo os transients
            // cujo parent já está no conjunto (ex.: popup irmão fora do ponteiro).
            if let Ok(cookie) = conn.query_tree(self.root)
                && let Ok(tree) = cookie.reply()
            {
                for win in tree.children {
                    if win == 0 || included.contains(&win) {
                        continue;
                    }
                    let parent = transient_parent(conn, win);
                    if let Some(parent) = parent
                        && included.contains(&parent)
                    {
                        included.push(win);
                        let info = window_rect_and_parent(
                            conn,
                            self.root,
                            win,
                            options.include_decorations,
                        );
                        if let Some(rect) = info.rect
                            && rect != (0, 0, 1, 1)
                        {
                            rects.push(rect);
                        }
                    }
                }
            }
            Ok(rects)
        })?;
        if rects.is_empty() {
            return self.capture_window(start, options);
        }
        let (rx, ry, rw, rh) = self.root_geometry;
        let mut x0 = rects.iter().map(|r| r.0).min().unwrap_or(0);
        let mut y0 = rects.iter().map(|r| r.1).min().unwrap_or(0);
        let mut x1 = rects.iter().map(|r| r.0 + r.2 as i32).max().unwrap_or(0);
        let mut y1 = rects.iter().map(|r| r.1 + r.3 as i32).max().unwrap_or(0);
        x0 = x0.max(rx);
        y0 = y0.max(ry);
        x1 = x1.min(rx + rw as i32);
        y1 = y1.min(ry + rh as i32);
        if x1 <= x0 || y1 <= y0 {
            return Err(CaptureError::CaptureFailed(
                "transients fora da raiz X11".into(),
            ));
        }
        let bw = (x1 - x0) as u32;
        let bh = (y1 - y0) as u32;
        let mut inner_opts = *options;
        inner_opts.include_cursor = false;
        inner_opts.include_shadow = false;
        let mut base = {
            let conn = self
                .conn
                .lock()
                .map_err(|_| CaptureError::Io("lock XCB".into()))?;
            self.capture_root_region(&conn, x0, y0, bw, bh, &inner_opts, None)?
        };
        let base_w = base.width as usize;
        let base_h = base.height as usize;
        // Máscara de clip region (união dos retângulos dos transients).
        let mut mask = vec![false; base_w * base_h];
        for &(wx, wy, ww, wh) in &rects {
            let ix0 = (wx - x0).max(0) as usize;
            let iy0 = (wy - y0).max(0) as usize;
            let ix1 = ((wx - x0) + ww as i32).clamp(0, base_w as i32) as usize;
            let iy1 = ((wy - y0) + wh as i32).clamp(0, base_h as i32) as usize;
            for py in iy0..iy1 {
                for px in ix0..ix1 {
                    mask[py * base_w + px] = true;
                }
            }
        }
        for (idx, &inside) in mask.iter().enumerate() {
            if !inside {
                let di = idx * 4;
                base.data[di..di + 4].fill(0);
            }
        }
        let (final_w, final_h, final_data, origin) = if options.include_shadow {
            let shadowed = add_soft_shadow_rgba(&base.data, base_w as u32, base_h as u32, 20)?;
            (
                base_w as u32 + 40,
                base_h as u32 + 40,
                shadowed,
                (x0 - 20, y0 - 20),
            )
        } else {
            (base_w as u32, base_h as u32, base.data, (x0, y0))
        };
        let mut out = rgba_image(final_data, final_w, final_h, None)?;
        if options.include_cursor {
            let cursor_pos = self.with_conn(|conn| pointer_position(conn, self.root))?;
            if let Some(cursor) = self.with_conn(|conn| Ok(fetch_cursor(conn)))? {
                blend_cursor_rgba(
                    &mut out.data,
                    out.width,
                    out.height,
                    origin,
                    cursor_pos,
                    &cursor,
                );
            }
        }
        Ok(out)
    }

    pub fn capture_workspace(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let (_, _, w, h) = self.root_geometry;
        self.with_conn(|conn| self.capture_root_region(conn, 0, 0, w, h, options, None))
    }

    pub fn capture_area(
        &self,
        area: CaptureArea,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.with_conn(|conn| {
            self.capture_root_region(conn, area.x, area.y, area.width, area.height, options, None)
        })
    }

    pub fn capture_active_screen(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.with_conn(|conn| {
            let (px, py) = pointer_position(conn, self.root)?;
            let monitor = monitor_at_point(&self.monitors, px, py)
                .cloned()
                .ok_or_else(|| {
                    CaptureError::CaptureFailed("nenhum monitor XCB encontrado".into())
                })?;
            self.capture_root_region(
                conn,
                monitor.x,
                monitor.y,
                monitor.width,
                monitor.height,
                options,
                None,
            )
        })
    }

    pub fn capture_active_window(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let window = self.active_window()?;
        self.capture_window(window, options)
    }

    pub fn capture_window_under_cursor(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let window = self.window_under_cursor()?;
        self.capture_window(window, options)
    }
}

impl CaptureBackend for XcbBackend {
    fn backend_name(&self) -> &'static str {
        "xcb"
    }

    fn capture_workspace(&self, options: &CaptureOptions) -> Result<CapturedImage, CaptureError> {
        XcbBackend::capture_workspace(self, options)
    }

    fn capture_active_screen(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        XcbBackend::capture_active_screen(self, options)
    }

    fn capture_screen(
        &self,
        screen: &str,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let monitor = self
            .monitors
            .iter()
            .find(|m| m.name.as_deref() == Some(screen))
            .cloned()
            .ok_or_else(|| {
                CaptureError::InvalidMetadata(format!("tela XCB nao encontrada: {screen}"))
            })?;
        self.with_conn(|conn| {
            self.capture_root_region(
                conn,
                monitor.x,
                monitor.y,
                monitor.width,
                monitor.height,
                options,
                None,
            )
        })
    }

    fn capture_active_window(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        XcbBackend::capture_active_window(self, options)
    }

    fn capture_interactive(
        &self,
        kind: InteractiveKind,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        match kind {
            InteractiveKind::Window => self.capture_window_under_cursor(options),
            InteractiveKind::Screen => self.capture_active_screen(options),
        }
    }

    fn capture_area(
        &self,
        area: CaptureArea,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        XcbBackend::capture_area(self, area, options)
    }
}

/// Soft drop shadow approximation for transient-with-parent: black shadow
/// composited with a box blur (radius 20, margin 40) under the image.
fn add_soft_shadow_rgba(
    data: &[u8],
    width: u32,
    height: u32,
    margin: u32,
) -> Result<Vec<u8>, CaptureError> {
    let w = width as usize;
    let h = height as usize;
    let m = margin as usize;
    let out_w = w + 2 * m;
    let out_h = h + 2 * m;
    if data.len() < w * h * 4 {
        return Err(CaptureError::InvalidPixelBuffer(
            "buffer menor que w*h*4".into(),
        ));
    }
    // Shadow silhouette in the output canvas.
    let mut alpha = vec![0u8; out_w * out_h];
    for y in 0..h {
        for x in 0..w {
            let src_alpha = data[(y * w + x) * 4 + 3];
            if src_alpha > 0 {
                alpha[(y + m) * out_w + (x + m)] = 200;
            }
        }
    }
    // Separable box blur, radius = margin/2 (10 for margin 20) twice for softness.
    let radius = (m / 2).max(1);
    for _ in 0..2 {
        alpha = box_blur(&alpha, out_w, out_h, radius);
    }
    let mut out = vec![0u8; out_w * out_h * 4];
    for y in 0..out_h {
        for x in 0..out_w {
            let a = alpha[y * out_w + x] as u32;
            let oi = (y * out_w + x) * 4;
            // Black premultiplied over transparent => (0,0,0,a).
            out[oi + 3] = a as u8;
        }
    }
    // Composite source image over the shadow at (m, m).
    for y in 0..h {
        for x in 0..w {
            let si = (y * w + x) * 4;
            let oi = ((y + m) * out_w + (x + m)) * 4;
            let sa = data[si + 3] as u32;
            let da = out[oi + 3] as u32;
            if sa == 0 {
                continue;
            }
            // Source is opaque (X11 captures have alpha 255); for general alpha:
            let out_a = sa + da * (255 - sa) / 255;
            for c in 0..3 {
                let sc = data[si + c] as u32 * sa / 255;
                let dc = out[oi + c] as u32 * da / 255;
                let prem = sc + dc * (255 - sa) / 255;
                out[oi + c] = (prem * 255)
                    .checked_div(out_a)
                    .map(|v| v.min(255) as u8)
                    .unwrap_or(0);
            }
            out[oi + 3] = out_a.min(255) as u8;
        }
    }
    Ok(out)
}

fn box_blur(src: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    let mut tmp = vec![0u8; src.len()];
    let mut out = vec![0u8; src.len()];
    let window = (2 * radius + 1) as u32;
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0u32;
            for dx in -(radius as isize)..=(radius as isize) {
                let xx = (x as isize + dx).clamp(0, width as isize - 1) as usize;
                sum += src[y * width + xx] as u32;
            }
            tmp[y * width + x] = (sum / window) as u8;
        }
    }
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0u32;
            for dy in -(radius as isize)..=(radius as isize) {
                let yy = (y as isize + dy).clamp(0, height as isize - 1) as usize;
                sum += tmp[yy * width + x] as u32;
            }
            out[y * width + x] = (sum / window) as u8;
        }
    }
    out
}

fn dbus_to_io(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::Io(format!("X11: {error}"))
}

fn pixmap_format(conn: &RustConnection, depth: u8) -> (u8, u8) {
    conn.setup()
        .pixmap_formats
        .iter()
        .find(|f| f.depth == depth)
        .map(|f| (f.bits_per_pixel, f.scanline_pad))
        .unwrap_or((depth, 32))
}

fn intern_atom(conn: &RustConnection, name: &str) -> Result<Atom, CaptureError> {
    Ok(conn
        .intern_atom(false, name.as_bytes())
        .map_err(dbus_to_io)?
        .reply()
        .map_err(dbus_to_io)?
        .atom)
}

fn atom_name(conn: &RustConnection, atom: Atom) -> Option<String> {
    conn.get_atom_name(atom)
        .ok()?
        .reply()
        .ok()
        .map(|r| String::from_utf8_lossy(&r.name).into_owned())
}

fn pointer_position(conn: &RustConnection, root: Window) -> Result<(i32, i32), CaptureError> {
    let reply = conn
        .query_pointer(root)
        .map_err(dbus_to_io)?
        .reply()
        .map_err(dbus_to_io)?;
    Ok((reply.root_x as i32, reply.root_y as i32))
}

fn query_monitors(
    conn: &RustConnection,
    root: Window,
    root_geometry: (i32, i32, u32, u32),
) -> Vec<MonitorRect> {
    if let Ok(cookie) = conn.randr_get_monitors(root, true) {
        if let Ok(reply) = cookie.reply() {
            if !reply.monitors.is_empty() {
                return reply
                    .monitors
                    .iter()
                    .map(|m| MonitorRect {
                        name: atom_name(conn, m.name),
                        x: m.x as i32,
                        y: m.y as i32,
                        width: m.width as u32,
                        height: m.height as u32,
                    })
                    .collect();
            }
        }
    }
    let (x, y, w, h) = root_geometry;
    vec![MonitorRect {
        name: None,
        x,
        y,
        width: w,
        height: h,
    }]
}

fn fetch_cursor(conn: &RustConnection) -> Option<CursorImage> {
    let reply = conn.xfixes_get_cursor_image().ok()?.reply().ok()?;
    if reply.width == 0 || reply.height == 0 {
        return None;
    }
    Some(CursorImage {
        width: reply.width,
        height: reply.height,
        xhot: reply.xhot,
        yhot: reply.yhot,
        pixels: reply.cursor_image,
    })
}

fn transient_parent(conn: &RustConnection, window: Window) -> Option<u32> {
    let atom = intern_atom(conn, WM_TRANSIENT_FOR).ok()?;
    let reply = conn
        .get_property(false, window, atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    reply
        .value32()
        .and_then(|mut it| it.next())
        .filter(|&w| w != 0)
}

struct TransientWindowInfo {
    parent: Option<u32>,
    rect: Option<(i32, i32, u32, u32)>,
}

fn window_rect_and_parent(
    conn: &RustConnection,
    root: Window,
    win: Window,
    include_decorations: bool,
) -> TransientWindowInfo {
    let parent = transient_parent(conn, win);
    let geo = conn.get_geometry(win).ok().and_then(|c| c.reply().ok());
    let tr = conn
        .translate_coordinates(win, root, 0, 0)
        .ok()
        .and_then(|c| c.reply().ok());
    let rect = match (geo, tr) {
        (Some(geo), Some(tr)) => {
            let extents = if include_decorations {
                frame_extents(conn, win)
            } else {
                None
            };
            Some(frame_geometry(
                tr.dst_x as i32,
                tr.dst_y as i32,
                geo.width as u32,
                geo.height as u32,
                extents,
            ))
        }
        _ => None,
    };
    TransientWindowInfo { parent, rect }
}

fn window_title(conn: &RustConnection, window: Window) -> Option<String> {
    if let Ok(atom) = intern_atom(conn, NET_WM_NAME) {
        if let Ok(cookie) = conn.get_property(false, window, atom, AtomEnum::ANY, 0, 1024) {
            if let Ok(reply) = cookie.reply() {
                if !reply.value.is_empty() {
                    return Some(String::from_utf8_lossy(&reply.value).into_owned());
                }
            }
        }
    }
    if let Ok(cookie) =
        conn.get_property(false, window, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 1024)
    {
        if let Ok(reply) = cookie.reply() {
            if !reply.value.is_empty() {
                return Some(String::from_utf8_lossy(&reply.value).into_owned());
            }
        }
    }
    None
}

fn frame_extents(conn: &RustConnection, window: Window) -> Option<[u32; 4]> {
    let atom = intern_atom(conn, NET_FRAME_EXTENTS).ok()?;
    let reply = conn
        .get_property(false, window, atom, AtomEnum::CARDINAL, 0, 4)
        .ok()?
        .reply()
        .ok()?;
    let values: Vec<u32> = reply.value32()?.collect();
    if values.len() >= 4 {
        Some([values[0], values[1], values[2], values[3]])
    } else {
        None
    }
}

/// Result of the XCB on-click shutter (see ImagePlatformXcb's OnClickEventFilter).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickOutcome {
    /// Primary button (1) released: take the screenshot now.
    Capture,
    /// Middle (2) or right (3) button: abort/cancel.
    Cancelled,
    /// Pointer grab failed: C++ falls back to capturing immediately.
    GrabFailed,
    /// Timeout elapsed waiting for a click.
    Timeout,
}

/// Button-release classification from ImagePlatformXcb::OnClickEventFilter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    Capture,
    Cancel,
    /// Mouse wheel (button >= 4): keep waiting (re-grab in C++).
    Wheel,
}

pub const fn classify_click_button(button: u8) -> ClickAction {
    match button {
        1 => ClickAction::Capture,
        2 | 3 => ClickAction::Cancel,
        _ => ClickAction::Wheel,
    }
}

fn create_crosshair_cursor(conn: &RustConnection) -> Option<Cursor> {
    // xcb-util-cursor tries "cross", "crosshair", "diamond-cross", "cross-reverse".
    // x11rb has no xcursor helper, so use the core "cursor" font glyphs:
    // XC_crosshair = 34, XC_cross = 30, XC_X_cursor = 0 fallback.
    let font: Font = conn.generate_id().ok()?;
    conn.open_font(font, b"cursor").ok()?.check().ok()?;
    let cursor: Cursor = conn.generate_id().ok()?;
    let mut created = false;
    for glyph in [34u16, 30u16] {
        if conn
            .create_glyph_cursor(
                cursor, font, font, glyph, glyph, 0xffff, 0xffff, 0xffff, 0, 0, 0,
            )
            .is_ok()
        {
            created = true;
            break;
        }
    }
    let _ = conn.close_font(font);
    if created { Some(cursor) } else { None }
}

impl XcbBackend {
    /// Grab the pointer on the root window for the on-click shutter:
    /// owner_events=false, ButtonRelease mask, pointer GrabMode::Sync,
    /// keyboard async, crosshair cursor, CURRENT_TIME (matches doGrabOnClick).
    /// Returns true on XCB_GRAB_STATUS_SUCCESS. The caller must consume the
    /// release event (wait_for_click) or call ungrab_pointer().
    pub fn grab_pointer_for_click(&self) -> Result<bool, CaptureError> {
        self.with_conn(|conn| {
            let cursor = create_crosshair_cursor(conn).unwrap_or(x11rb::NONE);
            let reply = conn
                .grab_pointer(
                    false,
                    self.root,
                    EventMask::BUTTON_RELEASE,
                    GrabMode::SYNC,
                    GrabMode::ASYNC,
                    x11rb::NONE,
                    cursor,
                    x11rb::CURRENT_TIME,
                )
                .map_err(dbus_to_io)?
                .reply()
                .map_err(dbus_to_io)?;
            if cursor != x11rb::NONE {
                let _ = conn.free_cursor(cursor);
            }
            let grabbed = reply.status == GrabStatus::SUCCESS;
            if grabbed {
                conn.allow_events(Allow::SYNC_POINTER, x11rb::CURRENT_TIME)
                    .map_err(dbus_to_io)?;
                conn.flush().map_err(dbus_to_io)?;
            }
            Ok(grabbed)
        })
    }

    /// Release an active on-click pointer grab.
    pub fn ungrab_pointer(&self) -> Result<(), CaptureError> {
        self.with_conn(|conn| {
            conn.ungrab_pointer(x11rb::CURRENT_TIME)
                .map_err(dbus_to_io)?;
            conn.flush().map_err(dbus_to_io)?;
            Ok(())
        })
    }

    /// Wait for the button release that finishes the on-click shutter.
    /// Button 1 => Capture, buttons 2/3 => Cancelled, wheel => keep waiting,
    /// timeout => Timeout, grab failure => GrabFailed (capture immediately).
    pub fn wait_for_click(
        &self,
        timeout: Option<std::time::Duration>,
    ) -> Result<ClickOutcome, CaptureError> {
        let deadline = timeout.map(|d| std::time::Instant::now() + d);
        self.with_conn(|conn| {
            loop {
                let cursor = create_crosshair_cursor(conn).unwrap_or(x11rb::NONE);
                let reply = conn
                    .grab_pointer(
                        false,
                        self.root,
                        EventMask::BUTTON_RELEASE,
                        GrabMode::SYNC,
                        GrabMode::ASYNC,
                        x11rb::NONE,
                        cursor,
                        x11rb::CURRENT_TIME,
                    )
                    .map_err(dbus_to_io)?
                    .reply()
                    .map_err(dbus_to_io)?;
                if cursor != x11rb::NONE {
                    let _ = conn.free_cursor(cursor);
                }
                if reply.status != GrabStatus::SUCCESS {
                    return Ok(ClickOutcome::GrabFailed);
                }
                conn.allow_events(Allow::SYNC_POINTER, x11rb::CURRENT_TIME)
                    .map_err(dbus_to_io)?;
                conn.flush().map_err(dbus_to_io)?;

                let action = loop {
                    if let Some(limit) = deadline {
                        if std::time::Instant::now() >= limit {
                            let _ = conn.ungrab_pointer(x11rb::CURRENT_TIME);
                            let _ = conn.flush();
                            return Ok(ClickOutcome::Timeout);
                        }
                    }
                    match conn.poll_for_event().map_err(dbus_to_io)? {
                        Some(Event::ButtonRelease(event)) => {
                            break classify_click_button(event.detail);
                        }
                        Some(_) => continue,
                        None => std::thread::sleep(std::time::Duration::from_millis(5)),
                    }
                };
                let _ = conn.ungrab_pointer(x11rb::CURRENT_TIME);
                let _ = conn.flush();
                match action {
                    ClickAction::Capture => return Ok(ClickOutcome::Capture),
                    ClickAction::Cancel => return Ok(ClickOutcome::Cancelled),
                    ClickAction::Wheel => continue,
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_at_point_and_fallback() {
        let monitors = vec![
            MonitorRect {
                name: Some("A".into()),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            MonitorRect {
                name: Some("B".into()),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
            },
        ];
        assert_eq!(
            monitor_at_point(&monitors, 100, 100)
                .unwrap()
                .name
                .as_deref(),
            Some("A")
        );
        assert_eq!(
            monitor_at_point(&monitors, 1920, 0)
                .unwrap()
                .name
                .as_deref(),
            Some("B")
        );
        assert_eq!(
            monitor_at_point(&monitors, 4479, 1439)
                .unwrap()
                .name
                .as_deref(),
            Some("B")
        );
        // Outside any monitor falls back to the first.
        assert_eq!(
            monitor_at_point(&monitors, 9999, 9999)
                .unwrap()
                .name
                .as_deref(),
            Some("A")
        );
        assert!(monitor_at_point(&[], 0, 0).is_none());
    }

    #[test]
    fn frame_geometry_uses_ewmh_extents() {
        assert_eq!(
            frame_geometry(100, 200, 800, 600, None),
            (100, 200, 800, 600)
        );
        // [left, right, top, bottom]
        assert_eq!(
            frame_geometry(100, 200, 800, 600, Some([10, 12, 30, 8])),
            (90, 170, 822, 638)
        );
        assert_eq!(
            frame_geometry(-5, -10, 100, 50, Some([4, 4, 4, 4])),
            (-9, -14, 108, 58)
        );
    }

    #[test]
    fn x11_bgrx_depth24_converts_to_rgba() {
        // 2x1 pixels B,G,R,X.
        let data = vec![30, 20, 10, 0, 60, 50, 40, 0];
        let rgba = x11_data_to_rgba(&data, 2, 1, 24, 32, 32).unwrap();
        assert_eq!(rgba, vec![10, 20, 30, 255, 40, 50, 60, 255]);
        // Missing buffer bytes are rejected.
        assert!(matches!(
            x11_data_to_rgba(&data[..4], 2, 1, 24, 32, 32),
            Err(CaptureError::InvalidPixelBuffer(_))
        ));
        // Unsupported depth.
        assert!(matches!(
            x11_data_to_rgba(&[0; 4], 1, 1, 4, 4, 32),
            Err(CaptureError::UnsupportedFormat(4))
        ));
    }

    #[test]
    fn x11_rgb565_and_gray_convert_and_handle_row_padding() {
        // 2 pixels: red (0xF800) and green (0x07E0), little-endian.
        let data = vec![0x00, 0xF8, 0xE0, 0x07];
        let rgba = x11_data_to_rgba(&data, 2, 1, 16, 16, 32).unwrap();
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 255, 0, 255]);
        // 1-pixel-wide 16bpp rows are padded to 32 bits (2 bytes padding per row).
        let padded = vec![0x00, 0xF8, 0xAA, 0xBB, 0x1F, 0x00, 0xCC, 0xDD]; // red; blue(0x001F)
        let rgba = x11_data_to_rgba(&padded, 1, 2, 16, 16, 32).unwrap();
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 0, 255, 255]);
        // 8-bit gray.
        let rgba = x11_data_to_rgba(&[0, 128, 255, 0], 2, 1, 8, 8, 32).unwrap();
        assert_eq!(rgba, vec![0, 0, 0, 255, 128, 128, 128, 255]);
    }

    #[test]
    fn depth1_and_depth30_native_conversions() {
        // 10 pixels de profundidade 1, scanline_pad 32 => 4 bytes por linha.
        // bits: 0,1,0,0,1,1,1,0,1,0 (LSB primeiro) => branco,preto,branco,branco,preto,preto,preto,branco,preto,branco
        let row = [0b0111_0010u8, 0b0000_0001u8, 0, 0];
        let rgba = x11_data_to_rgba(&row, 10, 1, 1, 1, 32).unwrap();
        assert_eq!(rgba.len(), 40);
        assert_eq!(&rgba[0..4], &[255, 255, 255, 255]);
        assert_eq!(&rgba[4..8], &[0, 0, 0, 255]);
        assert_eq!(&rgba[8..12], &[255, 255, 255, 255]);
        assert_eq!(&rgba[32..36], &[0, 0, 0, 255]);
        assert_eq!(&rgba[36..40], &[255, 255, 255, 255]);

        // 1 pixel RGB30: R=1023, G=512, B=0 => 255,128,0.
        let v: u32 = (1023u32 << 20) | (512u32 << 10);
        let data = v.to_le_bytes();
        let rgba30 = x11_data_to_rgba(&data, 1, 1, 30, 32, 32).unwrap();
        assert_eq!(rgba30, vec![255, 128, 0, 255]);
        assert_eq!(
            x11_data_to_rgba(&data, 1, 1, 30, 24, 32).unwrap_err(),
            CaptureError::UnsupportedFormat(30)
        );
    }

    #[test]
    fn cursor_blending_handles_hotspot_premultiplication_and_bounds() {
        let mut dst = vec![0u8; 4 * 4 * 4]; // transparent black? opaque black expected after; fill with blue
        for px in dst.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0, 0, 200, 255]);
        }
        // 2x2 cursor: pixel (0,0) opaque red, (1,0) semi-transparent white (a=128 premult=128),
        // (0,1) transparent green (a=0), (1,1) opaque green.
        let cursor = CursorImage {
            width: 2,
            height: 2,
            xhot: 0,
            yhot: 0,
            pixels: vec![0xFFFF0000, 0x80_80_80_80, 0x0000FF00, 0xFF00FF00],
        };
        // Position at (0,0) with hot (0,0), origin (0,0).
        blend_cursor_rgba(&mut dst, 4, 4, (0, 0), (0, 0), &cursor);
        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * 4 + x) * 4;
            [dst[i], dst[i + 1], dst[i + 2], dst[i + 3]]
        };
        assert_eq!(px(0, 0), [255, 0, 0, 255]); // opaque red
        // premult white 128 over blue(0,0,200): r=128+0*inv, g=128, b=128+200*127/255=228 (aprox), a=255
        assert_eq!(px(1, 0), [128, 128, 228, 255]);
        assert_eq!(px(0, 1), [0, 0, 200, 255]); // transparent pixel leaves dst
        assert_eq!(px(1, 1), [0, 255, 0, 255]);
        assert_eq!(px(2, 0), [0, 0, 200, 255]); // outside cursor unchanged

        // Hotspot shifts position: xhot=1 puts column 0 at x=-1, so only column 1 visible at x=0.
        let mut dst2 = vec![0u8; 4 * 4 * 4];
        for px in dst2.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0, 0, 200, 255]);
        }
        let cursor_hot = CursorImage {
            width: 2,
            height: 1,
            xhot: 1,
            yhot: 0,
            pixels: vec![0xFFFF0000, 0xFF00FF00],
        };
        blend_cursor_rgba(&mut dst2, 4, 1, (10, 10), (11, 10), &cursor_hot);
        // cursor_pos(11,10) - origin(10,10) - hot(1,0) = (0,0) => red at (0,0), green at (1,0)
        assert_eq!(&dst2[0..4], &[255, 0, 0, 255]);
        assert_eq!(&dst2[4..8], &[0, 255, 0, 255]);
    }

    #[test]
    fn soft_shadow_expands_canvas_and_composites_source() {
        // Imagem opaca vermelha 64x64 (janela realista: o blur some em imagens 2x2).
        let src_w = 64usize;
        let src_h = 64usize;
        let data = [255u8, 0, 0, 255].repeat(src_w * src_h);
        let out = add_soft_shadow_rgba(&data, src_w as u32, src_h as u32, 20).unwrap();
        let w = src_w + 40;
        let h = src_h + 40;
        assert_eq!(out.len(), w * h * 4);
        // Centro mantem o vermelho opaco da fonte.
        let ci = ((20 + src_h / 2) * w + (20 + src_w / 2)) * 4;
        assert_eq!(&out[ci..ci + 4], &[255, 0, 0, 255]);
        // Canto sem sombra nem fonte.
        let corner = &out[0..4];
        assert_eq!(&corner[0..3], &[0, 0, 0]);
        // A sombra borrada aparece logo a esquerda da imagem (x=15 < margem 20).
        let near = ((20 + src_h / 2) * w + 15) * 4;
        assert!(
            out[near + 3] > 0,
            "sombra deveria alcancar a margem borrada"
        );
    }

    #[test]
    fn click_button_classification_matches_onclick_event_filter() {
        // XCB_BUTTON_INDEX_1/2/3/4...
        assert_eq!(classify_click_button(1), ClickAction::Capture);
        assert_eq!(classify_click_button(2), ClickAction::Cancel);
        assert_eq!(classify_click_button(3), ClickAction::Cancel);
        for wheel in [4u8, 5, 6, 7, 8, 9] {
            assert_eq!(
                classify_click_button(wheel),
                ClickAction::Wheel,
                "button {wheel}"
            );
        }
    }
}
