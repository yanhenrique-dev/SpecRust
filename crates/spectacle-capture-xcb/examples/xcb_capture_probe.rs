//! CAP-17..25: prova ao vivo do backend XCB (X11/Xvfb). Com
//! `XCB_FIXTURE_EXPECT=1` valida pixels, geometria, decoração, cursor,
//! transients (com/sem sombra) contra a fixture `xcb_fixture`.
use spectacle_capture::orchestration::{GrabModeSet, ShutterModes};
use spectacle_capture::{CaptureArea, CaptureBackend, CaptureOptions, CapturedImage};
use spectacle_capture_xcb::XcbBackend;

fn px(image: &CapturedImage, x: u32, y: u32) -> [u8; 4] {
    if x >= image.width || y >= image.height {
        return [0, 0, 0, 0];
    }
    let rgba = image.to_rgba8().unwrap_or_default();
    let i = ((y * image.width + x) * 4) as usize;
    match rgba.get(i..i + 4) {
        Some([r, g, b, a]) => [*r, *g, *b, *a],
        _ => [0, 0, 0, 0],
    }
}

fn count_cursor_red(image: &CapturedImage) -> u32 {
    let rgba = image.to_rgba8().unwrap_or_default();
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 150 && p[0] > p[1].saturating_add(40) && p[0] > p[2].saturating_add(40))
        .count() as u32
}

fn count_pure_red(image: &CapturedImage) -> u32 {
    let rgba = image.to_rgba8().unwrap_or_default();
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] == 255 && p[1] == 0 && p[2] == 0 && p[3] == 255)
        .count() as u32
}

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
    let fixture = std::env::var_os("XCB_FIXTURE_EXPECT").is_some();
    let mut pass = 0u32;
    let mut fail = 0u32;
    let mut check = |name: &str, cond: bool, detail: String| {
        if cond {
            pass += 1;
            println!("XCB_TEST PASS {name} {detail}");
        } else {
            fail += 1;
            println!("XCB_TEST FAIL {name} {detail}");
        }
    };

    let options = CaptureOptions {
        include_cursor: false,
        include_decorations: false,
        include_shadow: false,
        native_size: true,
    };

    match backend.capture_workspace(&options) {
        Ok(img) => {
            println!(
                "workspace width={} height={} stride={} format={} bytes={} px5={:?}",
                img.width,
                img.height,
                img.stride,
                img.format.qimage_format(),
                img.data.len(),
                px(&img, 5, 5)
            );
            if fixture {
                check(
                    "workspace_root_pixel",
                    (img.width, img.height) == (800, 600) && px(&img, 5, 5) == [9, 90, 200, 255],
                    format!("{}x{} px={:?}", img.width, img.height, px(&img, 5, 5)),
                );
            }
        }
        Err(e) => println!("workspace_error={e}"),
    }
    match backend.capture_area(CaptureArea::new(50, 60, 64, 64), &options) {
        Ok(img) => {
            println!(
                "area64 width={} height={} stride={} has_caption={} bytes={} px0={:?}",
                img.width,
                img.height,
                img.stride,
                img.caption.is_some(),
                img.data.len(),
                px(&img, 0, 0)
            );
            if fixture {
                check(
                    "area_window_pixel",
                    (img.width, img.height) == (64, 64) && px(&img, 0, 0) == [200, 40, 20, 255],
                    format!("{}x{} px={:?}", img.width, img.height, px(&img, 0, 0)),
                );
            }
        }
        Err(e) => println!("area64_error={e}"),
    }
    match backend.capture_active_screen(&options) {
        Ok(img) => {
            println!(
                "active_screen width={} height={} stride={} bytes={} px5={:?}",
                img.width,
                img.height,
                img.stride,
                img.data.len(),
                px(&img, 5, 5)
            );
            if fixture {
                check(
                    "active_screen_root_pixel",
                    (img.width, img.height) == (800, 600) && px(&img, 5, 5) == [9, 90, 200, 255],
                    format!("{}x{} px={:?}", img.width, img.height, px(&img, 5, 5)),
                );
            }
        }
        Err(e) => println!("active_screen_error={e}"),
    }
    let options_deco = CaptureOptions {
        include_decorations: true,
        ..options
    };
    match backend.active_window() {
        Ok(win) => {
            println!("active_window id={win}");
            match backend.capture_window(win, &options) {
                Ok(img) => {
                    println!(
                        "active_window_capture width={} height={} caption={:?} px0={:?}",
                        img.width,
                        img.height,
                        img.caption,
                        px(&img, 0, 0)
                    );
                    if fixture {
                        check(
                            "active_window_client",
                            win != 0
                                && (img.width, img.height) == (200, 150)
                                && img.caption.as_deref() == Some("Janela A")
                                && px(&img, 0, 0) == [200, 40, 20, 255],
                            format!(
                                "id={win} {}x{} caption={:?} px={:?}",
                                img.width,
                                img.height,
                                img.caption,
                                px(&img, 0, 0)
                            ),
                        );
                    }
                }
                Err(e) => println!("active_window_capture_error={e}"),
            }
            match backend.capture_window(win, &options_deco) {
                Ok(img) => {
                    println!(
                        "active_window_decorated width={} height={} caption={:?} px0={:?} px10_20={:?}",
                        img.width,
                        img.height,
                        img.caption,
                        px(&img, 0, 0),
                        px(&img, 10, 20)
                    );
                    if fixture {
                        check(
                            "active_window_decorations_frame_extents",
                            (img.width, img.height) == (220, 175)
                                && img.caption.as_deref() == Some("Janela A")
                                && px(&img, 0, 0) == [33, 44, 55, 255]
                                && px(&img, 10, 20) == [200, 40, 20, 255],
                            format!(
                                "{}x{} px0={:?} px10_20={:?}",
                                img.width,
                                img.height,
                                px(&img, 0, 0),
                                px(&img, 10, 20)
                            ),
                        );
                    }
                }
                Err(e) => println!("active_window_decorated_error={e}"),
            }
            let options_window_shadow = CaptureOptions {
                include_shadow: true,
                ..options
            };
            match backend.capture_window(win, &options_window_shadow) {
                Ok(img) => {
                    println!(
                        "active_window_shadow width={} height={}",
                        img.width, img.height
                    );
                    if fixture {
                        check(
                            "active_window_ignores_shadow",
                            (img.width, img.height) == (200, 150),
                            format!("{}x{}", img.width, img.height),
                        );
                    }
                }
                Err(e) => println!("active_window_shadow_error={e}"),
            }
        }
        Err(e) => println!("active_window_error={e}"),
    }
    match backend.window_under_cursor() {
        Ok(win) => {
            println!("window_under_cursor id={win}");
            match backend.capture_window_under_cursor(&options) {
                Ok(img) => {
                    let no_cursor_red = count_cursor_red(&img);
                    println!(
                        "window_under_cursor_capture width={} height={} caption={:?} px0={:?} red={}",
                        img.width,
                        img.height,
                        img.caption,
                        px(&img, 0, 0),
                        no_cursor_red
                    );
                    if fixture {
                        check(
                            "window_under_cursor_popup_b",
                            win != 0
                                && (img.width, img.height) == (100, 80)
                                && img.caption.as_deref() == Some("Popup B")
                                && px(&img, 10, 10) == [20, 200, 40, 255]
                                && no_cursor_red == 0,
                            format!(
                                "id={win} {}x{} caption={:?} px={:?} red={}",
                                img.width,
                                img.height,
                                img.caption,
                                px(&img, 10, 10),
                                no_cursor_red
                            ),
                        );
                    }
                }
                Err(e) => println!("window_under_cursor_capture_error={e}"),
            }
            let options_cursor = CaptureOptions {
                include_cursor: true,
                ..options
            };
            match backend.capture_window_under_cursor(&options_cursor) {
                Ok(img) => {
                    let red = count_cursor_red(&img);
                    println!(
                        "window_under_cursor_cursor width={} height={} red_pixels={}",
                        img.width, img.height, red
                    );
                    if fixture {
                        check(
                            "window_under_cursor_blends_xfixes_cursor",
                            (img.width, img.height) == (100, 80) && red > 0,
                            format!("{}x{} red={red}", img.width, img.height),
                        );
                    }
                }
                Err(e) => println!("window_under_cursor_cursor_error={e}"),
            }
        }
        Err(e) => println!("window_under_cursor_error={e}"),
    }

    // CAP-20/23: TransientWithParent (A + B + C), clip region, sombra e cursor.
    match backend.capture_transient_with_parent(&options) {
        Ok(img) => {
            println!(
                "transient no_shadow width={} height={} pxA={:?} pxB={:?} pxC={:?} pxOut={:?}",
                img.width,
                img.height,
                px(&img, 20, 30),
                px(&img, 140, 90),
                px(&img, 180, 10),
                px(&img, 10, 5)
            );
            if fixture {
                check(
                    "transient_clip_region_includes_sibling_popup",
                    (img.width, img.height) == (230, 170)
                        && px(&img, 20, 30) == [200, 40, 20, 255]
                        && px(&img, 140, 90) == [20, 200, 40, 255]
                        && px(&img, 180, 10) == [88, 99, 111, 255]
                        && px(&img, 10, 5) == [0, 0, 0, 0],
                    format!("{}x{}", img.width, img.height),
                );
            }
        }
        Err(e) => println!("transient no_shadow_error={e}"),
    }
    let options_shadow = CaptureOptions {
        include_shadow: true,
        ..options
    };
    match backend.capture_transient_with_parent(&options_shadow) {
        Ok(img) => {
            println!(
                "transient shadow width={} height={} pxC={:?} pxOut={:?} shadowEdge={:?} corner={:?}",
                img.width,
                img.height,
                px(&img, 200, 30),
                px(&img, 30, 25),
                px(&img, 18, 38),
                px(&img, 0, 0)
            );
            if fixture {
                check(
                    "transient_soft_shadow_margin_40",
                    (img.width, img.height) == (270, 210)
                        && px(&img, 200, 30) == [88, 99, 111, 255]
                        && px(&img, 30, 25)[3] < 32
                        && px(&img, 30, 25)[0..3] == [0, 0, 0]
                        && px(&img, 18, 38)[3] > 0
                        && px(&img, 0, 0)[3] == 0,
                    format!(
                        "{}x{} edge={:?} corner={:?}",
                        img.width,
                        img.height,
                        px(&img, 18, 38),
                        px(&img, 0, 0)
                    ),
                );
            }
        }
        Err(e) => println!("transient shadow_error={e}"),
    }
    let options_transient_cursor = CaptureOptions {
        include_cursor: true,
        ..options
    };
    match backend.capture_transient_with_parent(&options_transient_cursor) {
        Ok(img) => {
            let red = count_pure_red(&img);
            println!(
                "transient cursor width={} height={} pure_red_pixels={}",
                img.width, img.height, red
            );
            if fixture {
                check(
                    "transient_blends_xfixes_cursor",
                    (img.width, img.height) == (230, 170) && red > 0,
                    format!("{}x{} pure_red={red}", img.width, img.height),
                );
            }
        }
        Err(e) => println!("transient cursor_error={e}"),
    }

    println!("XCB_SUMMARY fixture={fixture} pass={pass} fail={fail}");
    if fail > 0 {
        std::process::exit(1);
    }
}
