//! Operações de anotação e recorte sobre imagens RGBA em Rust puro (sem
//! KQuickImageEditor/Qt). Substitui as ferramentas básicas do editor.
#![allow(clippy::too_many_arguments)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeTool {
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Highlighter,
}

pub const DEFAULT_STROKE_COLOR: [u8; 4] = [255, 59, 48, 255];
pub const DEFAULT_HIGHLIGHTER_COLOR: [u8; 4] = [255, 235, 59, 110];
pub const DEFAULT_STROKE_WIDTH: f64 = 4.0;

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

/// Aplica a ferramenta escolhida diretamente no buffer RGBA.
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
    let stroke = (stroke_width * width_scale).max(1.0);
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
    }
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
    fn normalize_drag_orders_corners() {
        assert_eq!(
            normalize_drag((20.0, 30.0), (5.0, 10.0)),
            (5.0, 10.0, 15.0, 20.0)
        );
    }
}
