//! Operações de anotação e recorte sobre imagens RGBA em Rust puro (sem
//! KQuickImageEditor/Qt). Substitui as ferramentas básicas do editor.
#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;

use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache, Wrap};

pub const DEFAULT_TEXT_SIZE: f32 = 28.0;
pub const TEXT_COLOR: [u8; 4] = [255, 255, 255, 255];

thread_local! {
    static TEXT_CTX: RefCell<Option<(FontSystem, SwashCache)>> = const { RefCell::new(None) };
}

fn with_text_ctx<R>(f: impl FnOnce(&mut FontSystem, &mut SwashCache) -> R) -> R {
    TEXT_CTX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some((FontSystem::new(), SwashCache::new()));
        }
        let (font_system, cache) = slot.as_mut().expect("contexto de texto");
        f(font_system, cache)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeTool {
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Highlighter,
    Blur,
    Pixelate,
}

pub const DEFAULT_STROKE_COLOR: [u8; 4] = [255, 59, 48, 255];
pub const DEFAULT_HIGHLIGHTER_COLOR: [u8; 4] = [255, 235, 59, 110];
pub const DEFAULT_STROKE_WIDTH: f64 = 4.0;
pub const DEFAULT_BLUR_RADIUS: u32 = 8;
pub const DEFAULT_PIXELATE_BLOCK: u32 = 12;

fn blend_pixel(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 4],
    coverage: f32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let index = ((y as u32 * width + x as u32) * 4) as usize;
    let src_a = (color[3] as f32 / 255.0) * coverage.clamp(0.0, 1.0);
    if src_a <= 0.0 {
        return;
    }
    let dst_a = rgba[index + 3] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return;
    }
    for channel in 0..3 {
        let src = color[channel] as f32;
        let dst = rgba[index + channel] as f32;
        rgba[index + channel] = ((src * src_a + dst * dst_a * (1.0 - src_a)) / out_a).round() as u8;
    }
    rgba[index + 3] = (out_a * 255.0).round() as u8;
}

fn distance_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    let length_sq = dx * dx + dy * dy;
    if length_sq <= f64::EPSILON {
        return ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / length_sq).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

/// Desenha um segmento com pontas arredondadas e cobertura antialias.
pub fn draw_segment(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start: (f64, f64),
    end: (f64, f64),
    color: [u8; 4],
    stroke_width: f64,
) {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return;
    }
    let radius = (stroke_width / 2.0).max(0.5);
    let min_x = ((start.0.min(end.0) - radius - 1.0).floor() as i32).max(0);
    let max_x = ((start.0.max(end.0) + radius + 1.0).ceil() as i32).min(width as i32 - 1);
    let min_y = ((start.1.min(end.1) - radius - 1.0).floor() as i32).max(0);
    let max_y = ((start.1.max(end.1) + radius + 1.0).ceil() as i32).min(height as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let distance = distance_to_segment(
                x as f64 + 0.5,
                y as f64 + 0.5,
                start.0,
                start.1,
                end.0,
                end.1,
            );
            let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
            if coverage > 0.0 {
                blend_pixel(rgba, width, height, x, y, color, coverage as f32);
            }
        }
    }
}

pub fn draw_rectangle(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start: (f64, f64),
    end: (f64, f64),
    color: [u8; 4],
    stroke_width: f64,
) {
    let (x0, x1) = (start.0.min(end.0), start.0.max(end.0));
    let (y0, y1) = (start.1.min(end.1), start.1.max(end.1));
    draw_segment(rgba, width, height, (x0, y0), (x1, y0), color, stroke_width);
    draw_segment(rgba, width, height, (x0, y1), (x1, y1), color, stroke_width);
    draw_segment(rgba, width, height, (x0, y0), (x0, y1), color, stroke_width);
    draw_segment(rgba, width, height, (x1, y0), (x1, y1), color, stroke_width);
}

pub fn draw_ellipse(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start: (f64, f64),
    end: (f64, f64),
    color: [u8; 4],
    stroke_width: f64,
) {
    let center_x = (start.0 + end.0) / 2.0;
    let center_y = (start.1 + end.1) / 2.0;
    let radius_x = (end.0 - start.0).abs() / 2.0;
    let radius_y = (end.1 - start.1).abs() / 2.0;
    if radius_x < 0.5 || radius_y < 0.5 {
        draw_segment(rgba, width, height, start, end, color, stroke_width);
        return;
    }
    let steps = (((radius_x + radius_y) * 2.0).ceil() as usize).clamp(48, 720);
    let mut previous = (center_x + radius_x, center_y);
    for step in 1..=steps {
        let angle = std::f64::consts::TAU * step as f64 / steps as f64;
        let point = (
            center_x + radius_x * angle.cos(),
            center_y + radius_y * angle.sin(),
        );
        draw_segment(rgba, width, height, previous, point, color, stroke_width);
        previous = point;
    }
}

pub fn draw_arrow(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start: (f64, f64),
    end: (f64, f64),
    color: [u8; 4],
    stroke_width: f64,
) {
    draw_segment(rgba, width, height, start, end, color, stroke_width);
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1.0 {
        return;
    }
    let angle = dy.atan2(dx);
    let head_length = (length * 0.25).clamp(12.0, 32.0).min(length);
    let spread = std::f64::consts::FRAC_PI_6;
    for offset in [-spread, spread] {
        let head = (
            end.0 - head_length * (angle + offset).cos(),
            end.1 - head_length * (angle + offset).sin(),
        );
        draw_segment(rgba, width, height, end, head, color, stroke_width);
    }
}

/// Desenha um traço livre ligando os pontos em sequência (mão livre).
pub fn draw_polyline(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    points: &[(f64, f64)],
    color: [u8; 4],
    stroke_width: f64,
) {
    if points.len() < 2 {
        return;
    }
    for pair in points.windows(2) {
        draw_segment(rgba, width, height, pair[0], pair[1], color, stroke_width);
    }
}

/// Aplica desfoque de caixa separável (horizontal + vertical) na região.
pub fn blur_region(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start: (f64, f64),
    end: (f64, f64),
    radius: u32,
) {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return;
    }
    let (x0, y0, region_w, region_h) = normalize_drag(start, end);
    let Some((left, top, w, h)) = crop_rect_bounds(width, height, x0, y0, region_w, region_h)
    else {
        return;
    };
    let radius = radius.max(1) as i64;
    let w_usize = w as usize;
    let h_usize = h as usize;
    let mut source = vec![0u8; w_usize * h_usize * 4];
    for row in 0..h_usize {
        let src_start = (((top as usize + row) * width as usize) + left as usize) * 4;
        let dst_start = row * w_usize * 4;
        source[dst_start..dst_start + w_usize * 4]
            .copy_from_slice(&rgba[src_start..src_start + w_usize * 4]);
    }
    let mut temp = vec![0u8; source.len()];
    let horizontal_window = (radius * 2 + 1) as usize;
    for row in 0..h_usize {
        let mut sums = [0i64; 4];
        let row_start = row * w_usize * 4;
        for dx in -(radius as isize)..=(radius as isize) {
            let sx = dx.clamp(0, w as isize - 1) as usize;
            let idx = row_start + sx * 4;
            for channel in 0..4 {
                sums[channel] += source[idx + channel] as i64;
            }
        }
        for col in 0..w_usize {
            let dst_idx = row_start + col * 4;
            for channel in 0..4 {
                temp[dst_idx + channel] = (sums[channel] / horizontal_window as i64) as u8;
            }
            let remove_x = (col as isize - radius as isize).clamp(0, w as isize - 1) as usize;
            let add_x = (col as isize + radius as isize + 1).clamp(0, w as isize - 1) as usize;
            let remove_idx = row_start + remove_x * 4;
            let add_idx = row_start + add_x * 4;
            for channel in 0..4 {
                sums[channel] +=
                    source[add_idx + channel] as i64 - source[remove_idx + channel] as i64;
            }
        }
    }
    for col in 0..w_usize {
        let mut sums = [0i64; 4];
        for dy in -(radius as isize)..=(radius as isize) {
            let sy = dy.clamp(0, h as isize - 1) as usize;
            let idx = sy * w_usize * 4 + col * 4;
            for channel in 0..4 {
                sums[channel] += temp[idx + channel] as i64;
            }
        }
        for row in 0..h_usize {
            let dst_start = (((top as usize + row) * width as usize) + left as usize) * 4 + col * 4;
            for channel in 0..4 {
                rgba[dst_start + channel] = (sums[channel] / horizontal_window as i64) as u8;
            }
            let remove_y = (row as isize - radius as isize).clamp(0, h as isize - 1) as usize;
            let add_y = (row as isize + radius as isize + 1).clamp(0, h as isize - 1) as usize;
            let remove_idx = remove_y * w_usize * 4 + col * 4;
            let add_idx = add_y * w_usize * 4 + col * 4;
            for channel in 0..4 {
                sums[channel] += temp[add_idx + channel] as i64 - temp[remove_idx + channel] as i64;
            }
        }
    }
}

/// Pixeliza a região em blocos de `block_size` pixels (média por bloco).
pub fn pixelate_region(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start: (f64, f64),
    end: (f64, f64),
    block_size: u32,
) {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return;
    }
    let (x0, y0, region_w, region_h) = normalize_drag(start, end);
    let Some((left, top, w, h)) = crop_rect_bounds(width, height, x0, y0, region_w, region_h)
    else {
        return;
    };
    let block = block_size.max(1);
    let mut block_y = 0;
    while block_y < h {
        let height_px = block.min(h - block_y);
        let mut block_x = 0;
        while block_x < w {
            let width_px = block.min(w - block_x);
            let mut sums = [0i64; 4];
            let count = (width_px * height_px) as i64;
            for dy in 0..height_px {
                let row = top + block_y + dy;
                for dx in 0..width_px {
                    let col = left + block_x + dx;
                    let idx = ((row * width + col) * 4) as usize;
                    for channel in 0..4 {
                        sums[channel] += rgba[idx + channel] as i64;
                    }
                }
            }
            let average = [
                (sums[0] / count) as u8,
                (sums[1] / count) as u8,
                (sums[2] / count) as u8,
                (sums[3] / count) as u8,
            ];
            for dy in 0..height_px {
                let row = top + block_y + dy;
                for dx in 0..width_px {
                    let col = left + block_x + dx;
                    let idx = ((row * width + col) * 4) as usize;
                    rgba[idx..idx + 4].copy_from_slice(&average);
                }
            }
            block_x += block;
        }
        block_y += block;
    }
}

/// Indica se há fontes do sistema disponíveis para anotações de texto.
pub fn text_available() -> bool {
    with_text_ctx(|font_system, _| font_system.db_mut().faces().next().is_some())
}

/// Desenha texto multilinha com antialias usando as fontes do sistema.
/// `origin` é o canto superior esquerdo da primeira linha.
pub fn draw_text(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    origin: (f64, f64),
    text: &str,
    color: [u8; 4],
    font_size: f32,
) -> Result<(), String> {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return Err("buffer inválido para texto".to_string());
    }
    if text.is_empty() {
        return Ok(());
    }
    let font_size = font_size.max(6.0);
    let metrics = Metrics::new(font_size, (font_size * 1.2).max(font_size * 1.1));
    let drawn = with_text_ctx(|font_system, cache| {
        if font_system.db_mut().faces().next().is_none() {
            return false;
        }
        let mut buffer = Buffer::new(font_system, metrics);
        let mut buffer = buffer.borrow_with(font_system);
        buffer.set_size(None, None);
        buffer.set_wrap(Wrap::None);
        buffer.set_text(text, &Attrs::new(), Shaping::Advanced, None);
        let origin_x = origin.0 as i32;
        let origin_y = origin.1 as i32;
        buffer.draw(
            cache,
            Color::rgba(color[0], color[1], color[2], color[3]),
            |x, y, w, h, pixel| {
                let pixel_rgba = pixel.as_rgba();
                let coverage = pixel_rgba[3] as f32 / 255.0;
                if coverage <= 0.0 {
                    return;
                }
                for dy in 0..h.max(1) {
                    for dx in 0..w.max(1) {
                        let px = origin_x + x + dx as i32;
                        let py = origin_y + y + dy as i32;
                        blend_pixel(
                            rgba,
                            width,
                            height,
                            px,
                            py,
                            [pixel_rgba[0], pixel_rgba[1], pixel_rgba[2], 255],
                            coverage,
                        );
                    }
                }
            },
        );
        true
    });
    if drawn {
        Ok(())
    } else {
        Err("nenhuma fonte do sistema disponível para texto".to_string())
    }
}

/// Mede largura/altura aproximadas de um texto na fonte do sistema.
pub fn measure_text(text: &str, font_size: f32) -> Option<(f32, f32)> {
    let font_size = font_size.max(6.0);
    let metrics = Metrics::new(font_size, (font_size * 1.2).max(font_size * 1.1));
    with_text_ctx(|font_system, _| {
        font_system.db_mut().faces().next()?;
        let mut buffer = Buffer::new(font_system, metrics);
        let mut buffer = buffer.borrow_with(font_system);
        buffer.set_size(None, None);
        buffer.set_wrap(Wrap::None);
        buffer.set_text(text, &Attrs::new(), Shaping::Advanced, None);
        let mut width = 0.0f32;
        let mut height = 0.0f32;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            height = height.max(run.line_top + run.line_height);
        }
        Some((width, height))
    })
}

/// Desenha um marcador numerado (círculo vermelho com número branco centralizado).
pub fn draw_number_marker(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    center: (f64, f64),
    number: u32,
    stroke_width: f64,
) -> Result<(), String> {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return Err("buffer inválido para marcador".to_string());
    }
    let radius = (stroke_width * 4.0).max(16.0);
    let min_x = ((center.0 - radius - 1.0).floor() as i32).max(0);
    let max_x = ((center.0 + radius + 1.0).ceil() as i32).min(width as i32 - 1);
    let min_y = ((center.1 - radius - 1.0).floor() as i32).max(0);
    let max_y = ((center.1 + radius + 1.0).ceil() as i32).min(height as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = x as f64 + 0.5 - center.0;
            let dy = y as f64 + 0.5 - center.1;
            let distance = (dx * dx + dy * dy).sqrt();
            let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
            if coverage > 0.0 {
                blend_pixel(
                    rgba,
                    width,
                    height,
                    x,
                    y,
                    DEFAULT_STROKE_COLOR,
                    coverage as f32,
                );
            }
        }
    }
    let label = number.to_string();
    let font_size = (radius * 1.05).max(14.0) as f32;
    let (text_width, text_height) = measure_text(&label, font_size)
        .ok_or_else(|| "nenhuma fonte do sistema disponível para texto".to_string())?;
    let origin = (
        center.0 - text_width as f64 / 2.0,
        center.1 - text_height as f64 / 2.0,
    );
    draw_text(rgba, width, height, origin, &label, TEXT_COLOR, font_size)
}

/// Aplica a ferramenta escolhida diretamente no buffer RGBA usando as cores e
/// largura do editor padrão.
pub fn apply_shape(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    tool: ShapeTool,
    start: (f64, f64),
    end: (f64, f64),
    stroke_width: f64,
) {
    let (color, width_scale) = match tool {
        ShapeTool::Highlighter => (DEFAULT_HIGHLIGHTER_COLOR, 4.0),
        _ => (DEFAULT_STROKE_COLOR, 1.0),
    };
    apply_shape_styled(
        rgba,
        width,
        height,
        tool,
        start,
        end,
        color,
        (stroke_width * width_scale).max(1.0),
    );
}

/// Aplica a ferramenta escolhida com cor, largura de traço e parâmetros de
/// efeito (raio do desfoque e bloco do pixelado) explícitos.
pub fn apply_shape_styled_with_effect(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    tool: ShapeTool,
    start: (f64, f64),
    end: (f64, f64),
    color: [u8; 4],
    stroke_width: f64,
    blur_radius: u32,
    pixelate_block: u32,
) {
    let stroke = stroke_width.max(1.0);
    match tool {
        ShapeTool::Rectangle => {
            draw_rectangle(rgba, width, height, start, end, color, stroke);
        }
        ShapeTool::Ellipse => {
            draw_ellipse(rgba, width, height, start, end, color, stroke);
        }
        ShapeTool::Line => {
            draw_segment(rgba, width, height, start, end, color, stroke);
        }
        ShapeTool::Arrow => {
            draw_arrow(rgba, width, height, start, end, color, stroke);
        }
        ShapeTool::Highlighter => {
            draw_segment(rgba, width, height, start, end, color, stroke);
        }
        ShapeTool::Blur => {
            blur_region(rgba, width, height, start, end, blur_radius.max(1));
        }
        ShapeTool::Pixelate => {
            pixelate_region(rgba, width, height, start, end, pixelate_block.max(1));
        }
    }
}

/// Aplica a ferramenta escolhida com cor e largura de traço explícitas,
/// usando os parâmetros padrão de desfoque/pixelado.
pub fn apply_shape_styled(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    tool: ShapeTool,
    start: (f64, f64),
    end: (f64, f64),
    color: [u8; 4],
    stroke_width: f64,
) {
    apply_shape_styled_with_effect(
        rgba,
        width,
        height,
        tool,
        start,
        end,
        color,
        stroke_width,
        DEFAULT_BLUR_RADIUS,
        DEFAULT_PIXELATE_BLOCK,
    );
}

/// Limites inteiros `(x, y, largura, altura)` de um recorte, limitados à
/// imagem. Retorna `None` para região vazia.
pub fn crop_rect_bounds(
    width: u32,
    height: u32,
    x: f64,
    y: f64,
    region_width: f64,
    region_height: f64,
) -> Option<(u32, u32, u32, u32)> {
    if width == 0 || height == 0 || region_width <= 0.0 || region_height <= 0.0 {
        return None;
    }
    let x0 = x.floor().max(0.0) as u32;
    let y0 = y.floor().max(0.0) as u32;
    let x1 = ((x + region_width).ceil().max(0.0) as u32).min(width);
    let y1 = ((y + region_height).ceil().max(0.0) as u32).min(height);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some((x0, y0, x1 - x0, y1 - y0))
}

/// Recorta a região `[x, x+region_width) × [y, y+region_height)` em pixels,
/// limitando aos limites da imagem. Retorna `None` para região vazia.
pub fn crop_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    x: f64,
    y: f64,
    region_width: f64,
    region_height: f64,
) -> Option<(Vec<u8>, u32, u32)> {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return None;
    }
    let (x0, y0, new_width, new_height) =
        crop_rect_bounds(width, height, x, y, region_width, region_height)?;
    let mut out = Vec::with_capacity((new_width * new_height * 4) as usize);
    for row in y0..y0 + new_height {
        let start = ((row * width + x0) * 4) as usize;
        let end = start + (new_width * 4) as usize;
        out.extend_from_slice(&rgba[start..end]);
    }
    Some((out, new_width, new_height))
}

/// Retângulo normalizado a partir de dois pontos de arraste (em pixels).
pub fn normalize_drag(start: (f64, f64), end: (f64, f64)) -> (f64, f64, f64, f64) {
    let x = start.0.min(end.0);
    let y = start.1.min(end.1);
    let width = (end.0 - start.0).abs();
    let height = (end.1 - start.1).abs();
    (x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            data.extend_from_slice(&color);
        }
        data
    }

    fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * width + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    #[test]
    fn crop_extracts_region_and_clamps_bounds() {
        let mut rgba = Vec::new();
        for y in 0..4u8 {
            for x in 0..4u8 {
                rgba.extend_from_slice(&[x * 10, y * 10, 0, 255]);
            }
        }
        let (cropped, width, height) = crop_rgba(&rgba, 4, 4, 1.0, 1.0, 2.0, 2.0).unwrap();
        assert_eq!((width, height), (2, 2));
        assert_eq!(pixel(&cropped, width, 0, 0), [10, 10, 0, 255]);
        assert_eq!(pixel(&cropped, width, 1, 1), [20, 20, 0, 255]);
        let (clamped, width, height) = crop_rgba(&rgba, 4, 4, -5.0, -5.0, 100.0, 100.0).unwrap();
        assert_eq!((width, height), (4, 4));
        assert_eq!(clamped.len(), rgba.len());
        assert!(crop_rgba(&rgba, 4, 4, 10.0, 10.0, 2.0, 2.0).is_none());
        assert!(crop_rgba(&rgba, 4, 4, 0.0, 0.0, 0.0, 2.0).is_none());
    }

    #[test]
    fn rectangle_draws_border_and_preserves_interior() {
        let width = 32;
        let height = 32;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        apply_shape(
            &mut rgba,
            width,
            height,
            ShapeTool::Rectangle,
            (5.0, 5.0),
            (25.0, 25.0),
            4.0,
        );
        assert_eq!(pixel(&rgba, width, 5, 5), [255, 59, 48, 255]);
        assert_eq!(pixel(&rgba, width, 15, 5), [255, 59, 48, 255]);
        assert_eq!(pixel(&rgba, width, 15, 15), [0, 0, 0, 255]);
    }

    #[test]
    fn line_and_arrow_are_drawn() {
        let width = 64;
        let height = 64;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        apply_shape(
            &mut rgba,
            width,
            height,
            ShapeTool::Line,
            (2.0, 2.0),
            (60.0, 2.0),
            4.0,
        );
        assert_eq!(pixel(&rgba, width, 30, 2), [255, 59, 48, 255]);
        assert_eq!(pixel(&rgba, width, 30, 30), [0, 0, 0, 255]);
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        apply_shape(
            &mut rgba,
            width,
            height,
            ShapeTool::Arrow,
            (4.0, 32.0),
            (60.0, 32.0),
            4.0,
        );
        assert_eq!(pixel(&rgba, width, 30, 32), [255, 59, 48, 255]);
        // Ponta da seta: uma das duas hastes cruza a linha y=40 perto de x=48.
        let mut found_head = false;
        for x in 20..60 {
            if pixel(&rgba, width, x, 40)[0] > 200 {
                found_head = true;
                break;
            }
        }
        assert!(found_head, "haste da seta não desenhada");
    }

    #[test]
    fn ellipse_and_highlighter_blend() {
        let width = 64;
        let height = 64;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        apply_shape(
            &mut rgba,
            width,
            height,
            ShapeTool::Ellipse,
            (4.0, 4.0),
            (60.0, 60.0),
            4.0,
        );
        assert_eq!(pixel(&rgba, width, 32, 4), [255, 59, 48, 255]);
        assert_eq!(pixel(&rgba, width, 32, 32), [0, 0, 0, 255]);
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        apply_shape(
            &mut rgba,
            width,
            height,
            ShapeTool::Highlighter,
            (4.0, 32.0),
            (60.0, 32.0),
            4.0,
        );
        let blended = pixel(&rgba, width, 30, 32);
        assert!(blended[0] > 50 && blended[1] > 50, "{blended:?}");
        assert_eq!(blended[3], 255);
    }

    #[test]
    fn crop_rect_bounds_clamps_and_rejects_empty() {
        assert_eq!(
            crop_rect_bounds(100, 80, 10.0, 20.0, 30.0, 40.0),
            Some((10, 20, 30, 40))
        );
        assert_eq!(
            crop_rect_bounds(100, 80, -5.0, -5.0, 20.0, 20.0),
            Some((0, 0, 15, 15))
        );
        assert_eq!(
            crop_rect_bounds(100, 80, 95.0, 75.0, 30.0, 30.0),
            Some((95, 75, 5, 5))
        );
        assert_eq!(crop_rect_bounds(100, 80, 150.0, 0.0, 10.0, 10.0), None);
        assert_eq!(crop_rect_bounds(100, 80, 0.0, 0.0, 0.0, 10.0), None);
    }

    #[test]
    fn freehand_draws_segments_along_points() {
        let width = 64;
        let height = 64;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        draw_polyline(
            &mut rgba,
            width,
            height,
            &[(4.0, 4.0), (30.0, 4.0), (30.0, 40.0)],
            DEFAULT_STROKE_COLOR,
            4.0,
        );
        assert_eq!(pixel(&rgba, width, 16, 4), [255, 59, 48, 255]);
        assert_eq!(pixel(&rgba, width, 30, 20), [255, 59, 48, 255]);
        assert_eq!(pixel(&rgba, width, 10, 30), [0, 0, 0, 255]);
    }

    #[test]
    fn blur_region_smooths_inside_and_keeps_outside() {
        let width = 32;
        let height = 32;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        // Metade esquerda branca, direita preta dentro da região 8..24.
        for y in 0..height {
            for x in 8..16 {
                let idx = ((y * width + x) * 4) as usize;
                rgba[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        blur_region(&mut rgba, width, height, (8.0, 8.0), (24.0, 24.0), 2);
        let inside_edge = pixel(&rgba, width, 16, 16);
        assert!(
            inside_edge[0] > 20 && inside_edge[0] < 235,
            "borda deveria suavizar: {inside_edge:?}"
        );
        // Fora da região permanece intacto.
        assert_eq!(pixel(&rgba, width, 2, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(&rgba, width, 30, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(&rgba, width, 10, 2), [255, 255, 255, 255]);
    }

    #[test]
    fn pixelate_region_averages_blocks_and_keeps_outside() {
        let width = 48;
        let height = 48;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        for y in 0..height {
            for x in 0..width {
                if x < 12 && y < 12 {
                    let idx = ((y * width + x) * 4) as usize;
                    rgba[idx..idx + 4].copy_from_slice(&[200, 100, 50, 255]);
                }
            }
        }
        pixelate_region(&mut rgba, width, height, (0.0, 0.0), (24.0, 24.0), 12);
        // Bloco 0..12 continha só (200,100,50); bloco 12..24 era preto.
        assert_eq!(pixel(&rgba, width, 5, 5), [200, 100, 50, 255]);
        assert_eq!(pixel(&rgba, width, 20, 20), [0, 0, 0, 255]);
        // Bloco misto: metade colorida/metade preta em 0..12 x? usar novo teste simples.
        let mut mixed = solid(24, 24, [0, 0, 0, 255]);
        for y in 0..12 {
            for x in 0..6 {
                let idx = ((y * 24 + x) * 4) as usize;
                mixed[idx..idx + 4].copy_from_slice(&[200, 100, 50, 255]);
            }
        }
        pixelate_region(&mut mixed, 24, 24, (0.0, 0.0), (12.0, 12.0), 12);
        let avg = pixel(&mixed, 24, 0, 0);
        assert_eq!(avg, [100, 50, 25, 255]);
        assert_eq!(pixel(&mixed, 24, 20, 20), [0, 0, 0, 255]);
    }

    #[test]
    fn draw_text_renders_glyph_pixels_when_font_exists() {
        if !text_available() {
            return;
        }
        let width = 128;
        let height = 64;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        draw_text(
            &mut rgba,
            width,
            height,
            (4.0, 4.0),
            "Hi",
            [255, 0, 0, 255],
            DEFAULT_TEXT_SIZE,
        )
        .expect("texto");
        let colored = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[0] > 100 && pixel[1] < 80)
            .count();
        assert!(colored > 20, "poucos pixels de texto: {colored}");
        assert_eq!(pixel(&rgba, width, 120, 60), [0, 0, 0, 255]);
    }

    #[test]
    fn number_marker_draws_red_circle_and_number() {
        if !text_available() {
            return;
        }
        let width = 64;
        let height = 64;
        let mut rgba = solid(width, height, [0, 0, 0, 255]);
        draw_number_marker(&mut rgba, width, height, (32.0, 32.0), 1, 4.0).expect("marcador");
        // Borda superior do círculo (raio 16) fica vermelha.
        let edge = pixel(&rgba, width, 32, 17);
        assert!(edge[0] > 180 && edge[1] < 120, "borda: {edge:?}");
        // Há pixels brancos do número no interior.
        let white = (18..46)
            .flat_map(|y| (18..46).map(move |x| (x, y)))
            .filter(|(x, y)| pixel(&rgba, width, *x, *y)[1] > 200)
            .count();
        assert!(white > 5, "número branco ausente: {white}");
        assert_eq!(pixel(&rgba, width, 2, 2), [0, 0, 0, 255]);
    }

    #[test]
    fn normalize_drag_orders_corners() {
        assert_eq!(
            normalize_drag((20.0, 30.0), (5.0, 10.0)),
            (5.0, 10.0, 15.0, 20.0)
        );
    }
}
