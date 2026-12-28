//! Dados de tela/plataforma e geometria lógica das telas (migrado de
//! `screens_shim.cpp`). A enumeração de `QScreen` fica no thunk C++
//! `cpp/qt_ffi.cpp`; o parse, a união dos retângulos e o JSON de gravação
//! ficam em Rust.
use cxx_qt_lib::QRectF;

#[derive(Debug, Clone, PartialEq)]
pub struct ScreenEntry {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub dpr: f64,
}

pub fn entries() -> Vec<ScreenEntry> {
    crate::qt_ffi::screen_entries()
        .iter()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 6 {
                return None;
            }
            Some(ScreenEntry {
                name: parts[0].to_string(),
                x: parts[1].parse().ok()?,
                y: parts[2].parse().ok()?,
                width: parts[3].parse().ok()?,
                height: parts[4].parse().ok()?,
                dpr: parts[5].parse().ok()?,
            })
        })
        .collect()
}

pub fn platform_is_wayland() -> bool {
    crate::qt_ffi::platform_name().contains("wayland")
}

pub fn device_pixel_ratio() -> f64 {
    crate::qt_ffi::device_pixel_ratio()
}

type Rect = (f64, f64, f64, f64);

fn is_null(rect: &Rect) -> bool {
    rect.2 == 0.0 && rect.3 == 0.0
}

fn is_empty(rect: &Rect) -> bool {
    rect.2 <= 0.0 || rect.3 <= 0.0
}

/// `QRectF::united`: retângulo nulo devolve o outro; senão, a caixa envolvente.
fn united(a: Rect, b: Rect) -> Rect {
    if is_null(&a) {
        return b;
    }
    if is_null(&b) {
        return a;
    }
    let x1 = a.0.min(b.0);
    let y1 = a.1.min(b.1);
    let x2 = (a.0 + a.2).max(b.0 + b.2);
    let y2 = (a.1 + a.3).max(b.1 + b.3);
    (x1, y1, x2 - x1, y2 - y1)
}

/// Porta de `spectacle_qt_screens_rect`: união das telas; com `logical=true`
/// fora do Wayland, a origem é dividida pelo `devicePixelRatio` da aplicação.
pub fn screens_rect(logical: bool) -> QRectF {
    let dpr = device_pixel_ratio();
    let wayland = platform_is_wayland();
    let mut rect: Rect = (0.0, 0.0, 0.0, 0.0);
    for screen in entries() {
        let mut r: Rect = (screen.x, screen.y, screen.width, screen.height);
        if logical && !is_empty(&r) && !wayland {
            r = (r.0 / dpr, r.1 / dpr, r.2, r.3);
        }
        rect = united(rect, r);
    }
    QRectF::new(rect.0, rect.1, rect.2, rect.3)
}

/// Porta de `spectacle_qt_recording_screens_json`: uma linha por tela no
/// formato `nome\tx\ty\tlargura\taltura\tdpr\tíndice`.
pub fn recording_screens_json() -> String {
    entries()
        .iter()
        .enumerate()
        .map(|(index, screen)| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                screen.name,
                screen.x as i32,
                screen.y as i32,
                screen.width as i32,
                screen.height as i32,
                format_dpr(screen.dpr),
                index
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_dpr(dpr: f64) -> String {
    if dpr.fract() == 0.0 && dpr.abs() < 1e15 {
        format!("{}", dpr as i64)
    } else {
        format!("{dpr}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn united_ignores_null_rects_and_bounds_the_rest() {
        let null = (0.0, 0.0, 0.0, 0.0);
        let left = (0.0, 0.0, 1280.0, 720.0);
        let right = (1280.0, 0.0, 1920.0, 1080.0);
        assert_eq!(united(null, left), left);
        assert_eq!(united(left, null), left);
        assert_eq!(united(left, right), (0.0, 0.0, 3200.0, 1080.0));
    }

    #[test]
    fn empty_and_null_semantics_match_qrectf() {
        assert!(is_null(&(0.0, 0.0, 0.0, 0.0)));
        assert!(!is_null(&(1.0, 1.0, 0.0, 10.0)));
        assert!(is_empty(&(1.0, 1.0, 0.0, 10.0)));
        assert!(is_empty(&(1.0, 1.0, 10.0, -1.0)));
        assert!(!is_empty(&(1.0, 1.0, 10.0, 10.0)));
    }

    #[test]
    fn recording_json_formats_integer_and_fractional_dpr() {
        assert_eq!(format_dpr(1.0), "1");
        assert_eq!(format_dpr(1.5), "1.5");
        assert_eq!(format_dpr(1.25), "1.25");
    }
}
