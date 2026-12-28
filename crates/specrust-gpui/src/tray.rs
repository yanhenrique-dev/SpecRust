//! Bandeja do sistema (StatusNotifierItem) em Rust puro via `ksni`, sem
//! KStatusNotifierItem/Qt. O menu envia ações para a mesma fila de eventos IPC
//! do app; `handle.update` reflete o estado de gravação.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use ksni::menu::{MenuItem, StandardItem};
use ksni::{ToolTip, Tray};
use specrust_ipc::{ActionRequest, EventQueue, IpcEvent};

pub const TRAY_STOP_RECORDING_ACTION: &str = "__specrust_tray_stop_recording";
pub const TRAY_QUIT_ACTION: &str = "__specrust_tray_quit";

pub fn notify_action(queue: &EventQueue, action_name: &str) {
    queue.push(IpcEvent::Action(ActionRequest {
        action_name: action_name.to_string(),
        parameter: Vec::new(),
        platform_data: Default::default(),
    }));
}

pub struct SpecRustTray {
    recording: Arc<AtomicBool>,
    queue: EventQueue,
}

impl SpecRustTray {
    pub fn new(queue: EventQueue) -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(false)),
            queue,
        }
    }

    pub fn recording_flag(&self) -> Arc<AtomicBool> {
        self.recording.clone()
    }

    pub fn set_recording(&self, recording: bool) {
        self.recording.store(recording, Ordering::Relaxed);
    }

    fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }

    fn send(&self, action_name: &str) {
        notify_action(&self.queue, action_name);
    }
}

fn icon_32() -> ksni::Icon {
    static ICON: LazyLock<ksni::Icon> = LazyLock::new(|| {
        decode_icon(include_bytes!(
            "../../../packaging/icons/hicolor/32x32/apps/specrust.png"
        ))
    });
    ICON.clone()
}

fn icon_64() -> ksni::Icon {
    static ICON: LazyLock<ksni::Icon> = LazyLock::new(|| {
        decode_icon(include_bytes!(
            "../../../packaging/icons/hicolor/64x64/apps/specrust.png"
        ))
    });
    ICON.clone()
}

fn decode_icon(png: &[u8]) -> ksni::Icon {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .expect("ícone PNG embutido válido");
    let (width, height) = (image.width(), image.height());
    let mut data = image.into_rgba8().into_vec();
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1); // RGBA -> ARGB (formato SNI)
    }
    ksni::Icon {
        width: width as i32,
        height: height as i32,
        data,
    }
}

impl Tray for SpecRustTray {
    fn id(&self) -> String {
        "org.specrust.SpecRust".to_string()
    }

    fn title(&self) -> String {
        if self.is_recording() {
            "SpecRust — Gravando".to_string()
        } else {
            "SpecRust".to_string()
        }
    }

    fn status(&self) -> ksni::Status {
        ksni::Status::Active
    }

    fn icon_name(&self) -> String {
        if self.is_recording() {
            "media-record".to_string()
        } else {
            "specrust".to_string()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![icon_32(), icon_64()]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: self.icon_name(),
            icon_pixmap: Vec::new(),
            title: self.title(),
            description: if self.is_recording() {
                "Gravação de tela em andamento".to_string()
            } else {
                "Captura e gravação de tela".to_string()
            },
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send("OpenWithoutScreenshot");
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let recording = self.is_recording();
        vec![
            StandardItem {
                label: "Capturar tela inteira".to_string(),
                icon_name: "camera-photo".to_string(),
                activate: Box::new(|this: &mut Self| this.send("FullScreenScreenShot")),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Capturar região".to_string(),
                icon_name: "transform-crop".to_string(),
                activate: Box::new(|this: &mut Self| this.send("RectangularRegionScreenShot")),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Capturar janela ativa".to_string(),
                icon_name: "window".to_string(),
                activate: Box::new(|this: &mut Self| this.send("ActiveWindowScreenShot")),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Gravar tela".to_string(),
                icon_name: "media-record".to_string(),
                enabled: !recording,
                activate: Box::new(|this: &mut Self| this.send("RecordScreen")),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Gravar região".to_string(),
                icon_name: "media-record".to_string(),
                enabled: !recording,
                activate: Box::new(|this: &mut Self| this.send("RecordRegion")),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Gravar janela".to_string(),
                icon_name: "media-record".to_string(),
                enabled: !recording,
                activate: Box::new(|this: &mut Self| this.send("RecordWindow")),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Parar gravação".to_string(),
                icon_name: "media-playback-stop".to_string(),
                enabled: recording,
                activate: Box::new(|this: &mut Self| this.send(TRAY_STOP_RECORDING_ACTION)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Abrir SpecRust".to_string(),
                icon_name: "specrust".to_string(),
                activate: Box::new(|this: &mut Self| this.send("OpenWithoutScreenshot")),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Sair".to_string(),
                icon_name: "application-exit".to_string(),
                activate: Box::new(|this: &mut Self| this.send(TRAY_QUIT_ACTION)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_title_and_tooltip_reflect_recording_state() {
        let tray = SpecRustTray::new(EventQueue::new());
        assert_eq!(Tray::title(&tray), "SpecRust");
        assert_eq!(Tray::icon_name(&tray), "specrust");
        assert!(Tray::tool_tip(&tray).description.contains("Captura"));
        tray.set_recording(true);
        assert_eq!(Tray::title(&tray), "SpecRust — Gravando");
        assert_eq!(Tray::icon_name(&tray), "media-record");
        assert!(Tray::tool_tip(&tray).description.contains("Gravação"));
        assert_eq!(Tray::icon_pixmap(&tray).len(), 2);
        assert_eq!(Tray::icon_pixmap(&tray)[0].width, 32);
    }

    #[test]
    fn tray_activate_pushes_open_without_screenshot_action() {
        let queue = EventQueue::new();
        let mut tray = SpecRustTray::new(queue.clone());
        Tray::activate(&mut tray, 0, 0);
        let event = queue.try_pop().expect("ação na fila");
        match event {
            IpcEvent::Action(request) => assert_eq!(request.action_name, "OpenWithoutScreenshot"),
            other => panic!("evento inesperado: {other:?}"),
        }
    }

    #[test]
    fn tray_menu_callbacks_push_expected_actions() {
        let queue = EventQueue::new();
        let mut tray = SpecRustTray::new(queue.clone());
        let menu = Tray::menu(&tray);
        for (label, expected) in [
            ("Capturar tela inteira", "FullScreenScreenShot"),
            ("Gravar tela", "RecordScreen"),
            ("Gravar região", "RecordRegion"),
            ("Gravar janela", "RecordWindow"),
            ("Parar gravação", TRAY_STOP_RECORDING_ACTION),
            ("Abrir SpecRust", "OpenWithoutScreenshot"),
            ("Sair", TRAY_QUIT_ACTION),
        ] {
            let item = menu
                .iter()
                .find_map(|item| match item {
                    MenuItem::Standard(standard) if standard.label == label => Some(standard),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("item ausente: {label}"));
            (item.activate)(&mut tray);
            match queue.try_pop().expect("ação do menu") {
                IpcEvent::Action(request) => assert_eq!(request.action_name, expected),
                other => panic!("evento inesperado: {other:?}"),
            }
        }
    }

    #[test]
    fn tray_menu_has_capture_record_stop_open_quit() {
        let tray = SpecRustTray::new(EventQueue::new());
        let menu = Tray::menu(&tray);
        let labels: Vec<String> = menu
            .iter()
            .filter_map(|item| match item {
                MenuItem::Standard(item) => Some(item.label.clone()),
                _ => None,
            })
            .collect();
        assert!(labels.iter().any(|label| label == "Capturar tela inteira"));
        assert!(labels.iter().any(|label| label == "Gravar tela"));
        assert!(labels.iter().any(|label| label == "Gravar janela"));
        assert!(labels.iter().any(|label| label == "Parar gravação"));
        assert!(labels.iter().any(|label| label == "Sair"));
    }
}
