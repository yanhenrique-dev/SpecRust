//! CAP-03..13/16: servidor D-Bus fake de `org.kde.KWin.ScreenShot3`/`ScreenShot2`
//! para exercitar o `KWinBackend` real (métodos, options/flags, fd, metadados,
//! erros, cancelamento e timeout de 4 s) sem depender de um KWin com ScreenShot3.
//!
//! Uso: `dbus-run-session -- cargo run -q -p spectacle-capture-kwin --example kwin_mock_probe -- v3|v2`
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd as StdOwnedFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use spectacle_capture::{
    CaptureArea, CaptureBackend, CaptureError, CaptureOptions, InteractiveKind,
};
use spectacle_capture_kwin::KWinBackend;
use zbus::zvariant::{OwnedFd, OwnedValue, Value};

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.kde.KWin.ScreenShot3.Error")]
enum Shot3Error {
    #[zbus(error)]
    ZBus(zbus::Error),
    Cancelled,
    Failed(String),
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.kde.KWin.ScreenShot2.Error")]
enum Shot2Error {
    #[zbus(error)]
    ZBus(zbus::Error),
    Cancelled,
    Failed(String),
}

type Calls = Arc<Mutex<Vec<String>>>;

fn ov(value: impl Into<Value<'static>>) -> OwnedValue {
    OwnedValue::try_from(value.into()).expect("owned value")
}

fn summarize_options(options: &HashMap<String, OwnedValue>) -> String {
    let mut keys: Vec<String> = options.keys().cloned().collect();
    keys.sort();
    let get = |key: &str| -> Option<bool> {
        options
            .get(key)
            .and_then(|value| bool::try_from(value).ok())
    };
    format!(
        "keys={};cursor={:?};decoration={:?};shadow={:?};native={:?}",
        keys.join("+"),
        get("include-cursor"),
        get("include-decoration"),
        get("include-shadow"),
        get("native-resolution")
    )
}

fn image_bytes(width: u32, height: u32, format: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        if format == 16 {
            // QImage::Format_RGBX8888 -> alpha byte is ignored (0).
            data.extend_from_slice(&[rgba[0], rgba[1], rgba[2], 0]);
        } else {
            data.extend_from_slice(&rgba);
        }
    }
    data
}

fn metadata(
    width: u32,
    height: u32,
    format: u32,
    scale: f64,
    screen: &str,
    caption: &str,
) -> HashMap<String, OwnedValue> {
    let mut map = HashMap::new();
    map.insert("width".to_string(), ov(width));
    map.insert("height".to_string(), ov(height));
    map.insert("stride".to_string(), ov(width * 4));
    map.insert("format".to_string(), ov(format));
    map.insert("scale".to_string(), ov(scale));
    map.insert("type".to_string(), ov("raw"));
    map.insert("screen".to_string(), ov(screen.to_string()));
    map.insert("caption".to_string(), ov(caption.to_string()));
    map
}

fn pipe_fd(data: &[u8]) -> std::io::Result<OwnedFd> {
    let (reader, mut writer) = std::io::pipe()?;
    writer.write_all(data)?;
    drop(writer);
    Ok(StdOwnedFd::from(reader).into())
}

fn write_fd(fd: OwnedFd, data: &[u8]) -> std::io::Result<()> {
    let owned: StdOwnedFd = fd.into();
    let mut file = File::from(owned);
    file.write_all(data)?;
    file.flush()
}

struct Shot3 {
    calls: Calls,
}

#[zbus::interface(name = "org.kde.KWin.ScreenShot3")]
impl Shot3 {
    async fn capture_workspace(
        &self,
        options: HashMap<String, OwnedValue>,
    ) -> Result<(OwnedFd, HashMap<String, OwnedValue>), Shot3Error> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("CaptureWorkspace({})", summarize_options(&options)));
        let data = image_bytes(4, 3, 17, [10, 20, 30, 255]);
        let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
        Ok((fd, metadata(4, 3, 17, 1.0, "HDMI-A-1", "Workspace")))
    }

    async fn capture_active_screen(
        &self,
        options: HashMap<String, OwnedValue>,
    ) -> Result<(OwnedFd, HashMap<String, OwnedValue>), Shot3Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureActiveScreen({})",
            summarize_options(&options)
        ));
        let data = image_bytes(2, 2, 16, [11, 22, 33, 0]);
        let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
        Ok((fd, metadata(2, 2, 16, 2.0, "DP-1", "ActiveScreen")))
    }

    #[zbus(name = "CaptureScreen")]
    async fn capture_screen(
        &self,
        name: String,
        options: HashMap<String, OwnedValue>,
    ) -> Result<(OwnedFd, HashMap<String, OwnedValue>), Shot3Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureScreen({name},{})",
            summarize_options(&options)
        ));
        match name.as_str() {
            "__cancel__" => Err(Shot3Error::Cancelled),
            "__fail__" => Err(Shot3Error::Failed("boom".to_string())),
            "__slow__" => {
                std::thread::sleep(Duration::from_millis(4500));
                let data = image_bytes(1, 1, 17, [1, 1, 1, 255]);
                let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
                Ok((fd, metadata(1, 1, 17, 1.0, "slow", "Slow")))
            }
            "HDMI-A-1" => {
                let data = image_bytes(4, 2, 17, [200, 40, 20, 255]);
                let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
                Ok((fd, metadata(4, 2, 17, 1.0, "HDMI-A-1", "Tela A")))
            }
            "DP-1" => {
                let data = image_bytes(4, 2, 16, [20, 200, 40, 0]);
                let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
                Ok((fd, metadata(4, 2, 16, 2.0, "DP-1", "Tela B")))
            }
            _ => {
                let data = image_bytes(2, 1, 17, [5, 6, 7, 255]);
                let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
                Ok((fd, metadata(2, 1, 17, 1.0, "outra", "Outra")))
            }
        }
    }

    async fn capture_active_window(
        &self,
        options: HashMap<String, OwnedValue>,
    ) -> Result<(OwnedFd, HashMap<String, OwnedValue>), Shot3Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureActiveWindow({})",
            summarize_options(&options)
        ));
        let data = image_bytes(3, 2, 17, [7, 8, 9, 255]);
        let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
        Ok((fd, metadata(3, 2, 17, 1.0, "DP-1", "Janela Ativa")))
    }

    async fn capture_interactive(
        &self,
        kind: u32,
        options: HashMap<String, OwnedValue>,
    ) -> Result<(OwnedFd, HashMap<String, OwnedValue>), Shot3Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureInteractive(kind={kind},{})",
            summarize_options(&options)
        ));
        let data = image_bytes(2, 2, 17, [1, 2, 3, 255]);
        let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
        Ok((fd, metadata(2, 2, 17, 1.5, "HDMI-A-1", "Interactive")))
    }

    async fn capture_area(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        options: HashMap<String, OwnedValue>,
    ) -> Result<(OwnedFd, HashMap<String, OwnedValue>), Shot3Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureArea({x},{y},{width},{height},{})",
            summarize_options(&options)
        ));
        let data = image_bytes(width, height, 17, [55, 66, 77, 255]);
        let fd = pipe_fd(&data).map_err(|e| Shot3Error::Failed(e.to_string()))?;
        Ok((fd, metadata(width, height, 17, 1.0, "HDMI-A-1", "Area")))
    }
}

struct Shot2 {
    calls: Calls,
}

#[zbus::interface(name = "org.kde.KWin.ScreenShot2")]
impl Shot2 {
    async fn capture_workspace(
        &self,
        options: HashMap<String, OwnedValue>,
        fd: OwnedFd,
    ) -> Result<HashMap<String, OwnedValue>, Shot2Error> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("CaptureWorkspace({})", summarize_options(&options)));
        write_fd(fd, &image_bytes(4, 3, 17, [10, 20, 30, 255]))
            .map_err(|e| Shot2Error::Failed(e.to_string()))?;
        Ok(metadata(4, 3, 17, 1.0, "HDMI-A-1", "Workspace"))
    }

    async fn capture_active_screen(
        &self,
        options: HashMap<String, OwnedValue>,
        fd: OwnedFd,
    ) -> Result<HashMap<String, OwnedValue>, Shot2Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureActiveScreen({})",
            summarize_options(&options)
        ));
        write_fd(fd, &image_bytes(2, 2, 16, [11, 22, 33, 0]))
            .map_err(|e| Shot2Error::Failed(e.to_string()))?;
        Ok(metadata(2, 2, 16, 2.0, "DP-1", "ActiveScreen"))
    }

    #[zbus(name = "CaptureScreen")]
    async fn capture_screen(
        &self,
        name: String,
        options: HashMap<String, OwnedValue>,
        fd: OwnedFd,
    ) -> Result<HashMap<String, OwnedValue>, Shot2Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureScreen({name},{})",
            summarize_options(&options)
        ));
        match name.as_str() {
            "__cancel__" => Err(Shot2Error::Cancelled),
            "__fail__" => Err(Shot2Error::Failed("boom2".to_string())),
            "HDMI-A-1" => {
                write_fd(fd, &image_bytes(4, 2, 17, [200, 40, 20, 255]))
                    .map_err(|e| Shot2Error::Failed(e.to_string()))?;
                Ok(metadata(4, 2, 17, 1.0, "HDMI-A-1", "Tela A"))
            }
            "DP-1" => {
                write_fd(fd, &image_bytes(4, 2, 16, [20, 200, 40, 0]))
                    .map_err(|e| Shot2Error::Failed(e.to_string()))?;
                Ok(metadata(4, 2, 16, 2.0, "DP-1", "Tela B"))
            }
            _ => {
                write_fd(fd, &image_bytes(2, 1, 17, [5, 6, 7, 255]))
                    .map_err(|e| Shot2Error::Failed(e.to_string()))?;
                Ok(metadata(2, 1, 17, 1.0, "outra", "Outra"))
            }
        }
    }

    async fn capture_active_window(
        &self,
        options: HashMap<String, OwnedValue>,
        fd: OwnedFd,
    ) -> Result<HashMap<String, OwnedValue>, Shot2Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureActiveWindow({})",
            summarize_options(&options)
        ));
        write_fd(fd, &image_bytes(3, 2, 17, [7, 8, 9, 255]))
            .map_err(|e| Shot2Error::Failed(e.to_string()))?;
        Ok(metadata(3, 2, 17, 1.0, "DP-1", "Janela Ativa"))
    }

    async fn capture_interactive(
        &self,
        kind: u32,
        options: HashMap<String, OwnedValue>,
        fd: OwnedFd,
    ) -> Result<HashMap<String, OwnedValue>, Shot2Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureInteractive(kind={kind},{})",
            summarize_options(&options)
        ));
        write_fd(fd, &image_bytes(2, 2, 17, [1, 2, 3, 255]))
            .map_err(|e| Shot2Error::Failed(e.to_string()))?;
        Ok(metadata(2, 2, 17, 1.5, "HDMI-A-1", "Interactive"))
    }

    async fn capture_area(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        options: HashMap<String, OwnedValue>,
        fd: OwnedFd,
    ) -> Result<HashMap<String, OwnedValue>, Shot2Error> {
        self.calls.lock().unwrap().push(format!(
            "CaptureArea({x},{y},{width},{height},{})",
            summarize_options(&options)
        ));
        write_fd(fd, &image_bytes(width, height, 17, [55, 66, 77, 255]))
            .map_err(|e| Shot2Error::Failed(e.to_string()))?;
        Ok(metadata(width, height, 17, 1.0, "HDMI-A-1", "Area"))
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "v3".to_string());
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let builder = zbus::blocking::connection::Builder::session()
        .expect("session bus")
        .name("org.kde.KWin")
        .expect("request name");
    let builder = match mode.as_str() {
        "v3" => builder
            .serve_at(
                "/org/kde/KWin/ScreenShot3",
                Shot3 {
                    calls: calls.clone(),
                },
            )
            .expect("serve v3"),
        "v2" => builder
            .serve_at(
                "/org/kde/KWin/ScreenShot2",
                Shot2 {
                    calls: calls.clone(),
                },
            )
            .expect("serve v2"),
        other => {
            eprintln!("modo desconhecido: {other}");
            std::process::exit(2);
        }
    };
    let _server = builder.build().expect("mock server connection");

    let mut pass = 0u32;
    let mut fail = 0u32;
    let mut check = |name: &str, cond: bool, detail: String| {
        if cond {
            pass += 1;
            println!("MOCK_KWIN_TEST PASS {name} {detail}");
        } else {
            fail += 1;
            println!("MOCK_KWIN_TEST FAIL {name} {detail}");
        }
    };

    let backend = match KWinBackend::connect() {
        Ok(backend) => backend,
        Err(error) => {
            println!("MOCK_KWIN_TEST FAIL connect {error}");
            std::process::exit(1);
        }
    };
    let expected_version = if mode == "v3" {
        "ScreenShot3"
    } else {
        "ScreenShot2"
    };
    check(
        "version_detection",
        backend.version().as_str() == expected_version,
        format!("version={}", backend.version().as_str()),
    );
    let (normal_timeout, interactive_timeout) = backend.call_timeouts();
    check(
        "call_timeouts",
        normal_timeout == Some(Duration::from_millis(4000))
            && interactive_timeout == Some(Duration::from_millis(60000)),
        format!("{normal_timeout:?}/{interactive_timeout:?}"),
    );

    let options_all = CaptureOptions {
        include_cursor: true,
        include_decorations: true,
        include_shadow: true,
        native_size: true,
    };

    match backend.capture_workspace(&options_all) {
        Ok(image) => {
            let rgba = image.to_rgba8().unwrap_or_default();
            check(
                "capture_workspace",
                image.width == 4
                    && image.height == 3
                    && image.scale == 1.0
                    && image.screen.as_deref() == Some("HDMI-A-1")
                    && image.caption.as_deref() == Some("Workspace")
                    && rgba.starts_with(&[10, 20, 30, 255]),
                format!(
                    "{}x{} scale={} screen={:?} caption={:?} rgba0={:?}",
                    image.width,
                    image.height,
                    image.scale,
                    image.screen,
                    image.caption,
                    rgba.get(0..4)
                ),
            );
        }
        Err(error) => check("capture_workspace", false, format!("{error}")),
    }

    match backend.capture_screen("HDMI-A-1", &options_all) {
        Ok(image) => {
            let rgba = image.to_rgba8().unwrap_or_default();
            check(
                "capture_screen_hdmi",
                image.width == 4
                    && image.height == 2
                    && image.scale == 1.0
                    && image.screen.as_deref() == Some("HDMI-A-1")
                    && image.caption.as_deref() == Some("Tela A")
                    && rgba.starts_with(&[200, 40, 20, 255]),
                format!(
                    "{}x{} scale={} screen={:?} caption={:?} rgba0={:?}",
                    image.width,
                    image.height,
                    image.scale,
                    image.screen,
                    image.caption,
                    rgba.get(0..4)
                ),
            );
        }
        Err(error) => check("capture_screen_hdmi", false, format!("{error}")),
    }

    match backend.capture_screen("DP-1", &options_all) {
        Ok(image) => {
            let rgba = image.to_rgba8().unwrap_or_default();
            check(
                "capture_screen_dp",
                image.width == 4
                    && image.height == 2
                    && image.scale == 2.0
                    && image.format.qimage_format() == 16
                    && image.caption.as_deref() == Some("Tela B")
                    && rgba.starts_with(&[20, 200, 40, 255]),
                format!(
                    "{}x{} scale={} format={} caption={:?} rgba0={:?}",
                    image.width,
                    image.height,
                    image.scale,
                    image.format.qimage_format(),
                    image.caption,
                    rgba.get(0..4)
                ),
            );
        }
        Err(error) => check("capture_screen_dp", false, format!("{error}")),
    }

    match backend.capture_active_screen(&options_all) {
        Ok(image) => check(
            "capture_active_screen",
            image.width == 2
                && image.height == 2
                && image.scale == 2.0
                && image.screen.as_deref() == Some("DP-1")
                && image.caption.as_deref() == Some("ActiveScreen"),
            format!(
                "{}x{} scale={} screen={:?}",
                image.width, image.height, image.scale, image.screen
            ),
        ),
        Err(error) => check("capture_active_screen", false, format!("{error}")),
    }

    match backend.capture_active_window(&options_all) {
        Ok(image) => check(
            "capture_active_window",
            image.width == 3
                && image.height == 2
                && image.screen.as_deref() == Some("DP-1")
                && image.caption.as_deref() == Some("Janela Ativa"),
            format!(
                "{}x{} screen={:?} caption={:?}",
                image.width, image.height, image.screen, image.caption
            ),
        ),
        Err(error) => check("capture_active_window", false, format!("{error}")),
    }

    match backend.capture_interactive(InteractiveKind::Window, &options_all) {
        Ok(image) => check(
            "capture_interactive",
            image.width == 2
                && image.height == 2
                && image.scale == 1.5
                && image.caption.as_deref() == Some("Interactive"),
            format!(
                "{}x{} scale={} caption={:?}",
                image.width, image.height, image.scale, image.caption
            ),
        ),
        Err(error) => check("capture_interactive", false, format!("{error}")),
    }

    match backend.capture_area(CaptureArea::new(5, 6, 7, 8), &options_all) {
        Ok(image) => check(
            "capture_area",
            image.width == 7 && image.height == 8 && image.caption.as_deref() == Some("Area"),
            format!(
                "{}x{} caption={:?}",
                image.width, image.height, image.caption
            ),
        ),
        Err(error) => check("capture_area", false, format!("{error}")),
    }

    // Flags false: V3 omite cursor/decoration e inclui include-shadow=false;
    // V2 envia todos os booleanos e omite native-resolution.
    let options_min = CaptureOptions {
        include_cursor: false,
        include_decorations: false,
        include_shadow: false,
        native_size: false,
    };
    let _ = backend.capture_screen("HDMI-A-1", &options_min);
    {
        let calls = calls.lock().unwrap();
        let summary = calls.join("\n");
        println!("MOCK_KWIN_CALLS_BEGIN\n{summary}\nMOCK_KWIN_CALLS_END");
        let last = calls
            .iter()
            .rev()
            .find(|c| c.starts_with("CaptureScreen(HDMI-A-1"))
            .cloned()
            .unwrap_or_default();
        if mode == "v3" {
            check(
                "options_v3_all_true",
                summary.contains("CaptureScreen(HDMI-A-1,keys=include-cursor+include-decoration+include-shadow+native-resolution;cursor=Some(true);decoration=Some(true);shadow=Some(true);native=Some(true))"),
                "keys all true".to_string(),
            );
            check(
                "options_v3_all_false",
                last.contains("keys=include-shadow;cursor=None;decoration=None;shadow=Some(false);native=None"),
                last.clone(),
            );
        } else {
            check(
                "options_v2_all_true",
                summary.contains("CaptureScreen(HDMI-A-1,keys=include-cursor+include-decoration+include-shadow+native-resolution;cursor=Some(true);decoration=Some(true);shadow=Some(true);native=Some(true))"),
                "keys all true".to_string(),
            );
            check(
                "options_v2_all_false",
                last.contains("keys=include-cursor+include-decoration+include-shadow;cursor=Some(false);decoration=Some(false);shadow=Some(false);native=None"),
                last.clone(),
            );
        }
        check(
            "interactive_kind_window",
            summary.contains("CaptureInteractive(kind=0"),
            "kind=0".to_string(),
        );
        check(
            "area_args",
            summary.contains("CaptureArea(5,6,7,8,"),
            "5,6,7,8".to_string(),
        );
    }

    let cancel = backend.capture_screen("__cancel__", &options_min);
    check(
        "cancel_maps_to_cancelled",
        cancel == Err(CaptureError::Cancelled),
        format!("{cancel:?}"),
    );
    let failed = backend.capture_screen("__fail__", &options_min);
    check(
        "error_name_and_detail_preserved",
        matches!(&failed, Err(CaptureError::Dbus(message)) if message.contains("Error.Failed") && message.contains("boom")),
        format!("{failed:?}"),
    );

    if mode == "v3" {
        let started = Instant::now();
        let slow = backend.capture_screen("__slow__", &options_min);
        let elapsed = started.elapsed();
        check(
            "normal_method_timeout_4s",
            slow.is_err()
                && elapsed >= Duration::from_millis(3500)
                && elapsed <= Duration::from_millis(7000),
            format!("elapsed={}ms result={slow:?}", elapsed.as_millis()),
        );
    }

    println!(
        "MOCK_KWIN_SUMMARY mode={mode} pass={pass} fail={fail} backend={} version={}",
        backend.backend_name(),
        backend.version().as_str()
    );
    if fail > 0 {
        std::process::exit(1);
    }
}
