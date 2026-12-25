//! Prova ao vivo do backend XCB (X11/XWayland). Nao salva nem imprime pixels.
use spectacle_capture::orchestration::{GrabModeSet, ShutterModes};
use spectacle_capture::{CaptureArea, CaptureBackend, CaptureOptions};
use spectacle_capture_xcb::XcbBackend;

fn main() {
    let backend = match XcbBackend::connect() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("XCB_UNAVAILABLE: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "backend={} monitors={} supported_modes_bits={} shutters_bits={}",
        backend.backend_name(),
        backend.monitors().len(),
        backend.supported_grab_modes().bits(),
        backend.supported_shutter_modes().bits()
    );
    for m in backend.monitors() {
        println!(
            "monitor name={:?} x={} y={} width={} height={}",
            m.name, m.x, m.y, m.width, m.height
        );
    }
    let expected_modes = if backend.monitors().len() > 1 {
        GrabModeSet::xcb(2)
    } else {
        GrabModeSet::xcb(1)
    };
    println!(
        "modes_match={} shutters_match={}",
        backend.supported_grab_modes() == expected_modes,
        backend.supported_shutter_modes() == ShutterModes::xcb()
    );
    let options = CaptureOptions {
        include_cursor: false,
        include_decorations: false,
        include_shadow: false,
        native_size: true,
    };

    match backend.capture_workspace(&options) {
        Ok(img) => println!(
            "workspace width={} height={} stride={} format={} bytes={}",
            img.width,
            img.height,
            img.stride,
            img.format.qimage_format(),
            img.data.len()
        ),
        Err(e) => println!("workspace_error={e}"),
    }
    match backend.capture_area(CaptureArea::new(0, 0, 64, 64), &options) {
        Ok(img) => println!(
            "area64 width={} height={} stride={} has_caption={} bytes={}",
            img.width,
            img.height,
            img.stride,
            img.caption.is_some(),
            img.data.len()
        ),
        Err(e) => println!("area64_error={e}"),
    }
    match backend.capture_active_screen(&options) {
        Ok(img) => println!(
            "active_screen width={} height={} stride={} bytes={}",
            img.width,
            img.height,
            img.stride,
            img.data.len()
        ),
        Err(e) => println!("active_screen_error={e}"),
    }
    match backend.active_window() {
        Ok(win) => match backend.capture_window(win, &options) {
            Ok(img) => println!(
                "active_window id={win} width={} height={} has_caption={} bytes={}",
                img.width,
                img.height,
                img.caption.is_some(),
                img.data.len()
            ),
            Err(e) => println!("active_window_capture_error={e}"),
        },
        Err(e) => println!("active_window_error={e}"),
    }
    match backend.window_under_cursor() {
        Ok(win) => match backend.capture_window_under_cursor(&options) {
            Ok(img) => println!(
                "window_under_cursor id={win} width={} height={} has_caption={} bytes={}",
                img.width,
                img.height,
                img.caption.is_some(),
                img.data.len()
            ),
            Err(e) => println!("window_under_cursor_capture_error={e}"),
        },
        Err(e) => println!("window_under_cursor_error={e}"),
    }
}
