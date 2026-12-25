//! Prova ao vivo do backend KWin (ScreenShot2/3) usando o crate real.
//! Uso: cargo run -p spectacle-capture-kwin --example kwin_capture_probe

use spectacle_capture::{CaptureArea, CaptureBackend, CaptureOptions};
use spectacle_capture_kwin::KWinBackend;

fn main() {
    let backend = match KWinBackend::connect() {
        Ok(backend) => backend,
        Err(error) => {
            eprintln!("CAPTURE_BACKEND_UNAVAILABLE: {error}");
            std::process::exit(1);
        }
    };
    println!(
        "backend={} version={}",
        backend.backend_name(),
        backend.version().as_str()
    );
    let options = CaptureOptions {
        include_cursor: false,
        include_decorations: false,
        include_shadow: false,
        native_size: true,
    };

    match backend.capture_area(CaptureArea::new(0, 0, 64, 64), &options) {
        Ok(image) => {
            let rgba = image.to_rgba8().expect("converter RGBA");
            println!(
                "area=64x64 width={} height={} stride={} format={} scale={} bytes={} rgba_bytes={}",
                image.width,
                image.height,
                image.stride,
                image.format.qimage_format(),
                image.scale,
                image.data.len(),
                rgba.len()
            );
        }
        Err(error) => {
            eprintln!("AREA_FAILED: {error}");
            std::process::exit(2);
        }
    }

    match backend.capture_active_screen(&options) {
        Ok(image) => {
            let rgba_len = image.width as usize * image.height as usize * 4;
            // Valida a conversão sem imprimir pixels da tela.
            match image.to_rgba8() {
                Ok(rgba) => println!(
                    "active_screen width={} height={} stride={} format={} scale={} screen={:?} bytes={} rgba_bytes={} expected_rgba={}",
                    image.width,
                    image.height,
                    image.stride,
                    image.format.qimage_format(),
                    image.scale,
                    image.screen,
                    image.data.len(),
                    rgba.len(),
                    rgba_len
                ),
                Err(error) => {
                    eprintln!("RGBA_FAILED: {error}");
                    std::process::exit(3);
                }
            }
        }
        Err(error) => {
            eprintln!("ACTIVE_SCREEN_FAILED: {error}");
            std::process::exit(2);
        }
    }
}
