//! UI GPUI 0.3 (substitui QML/Kirigami + cxx-qt).
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, FontWeight, ImageSource, IntoElement, ObjectFit,
    Render, RenderImage, Styled, StyledImage, Window, WindowBounds, WindowOptions, div, img,
    prelude::*, px, rgb, size,
};
use gpui_platform::application;
use specrust_config::Settings;
use specrust_domain::CaptureMode;

use crate::capture::{self, CaptureFrame, RuntimePlatform, grab_mode_for_capture_mode};
use crate::config as app_config;
use crate::export;
use crate::i18n;

#[derive(Debug, Clone)]
pub enum Startup {
    Dialog,
    AutoCapture(i32),
    EditExisting(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Launch,
    Viewer,
    Settings,
}

struct DisplayedImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    render: Arc<RenderImage>,
    title: String,
}

pub struct SpecRustApp {
    settings: Settings,
    page: Page,
    image: Option<DisplayedImage>,
    status: Option<String>,
    error: Option<String>,
    platform: RuntimePlatform,
    ocr_text: Option<String>,
    ocr_running: bool,
}

fn render_image_from_rgba(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Arc<RenderImage>, String> {
    let mut bgra = rgba.to_vec();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(width, height, bgra)
        .ok_or_else(|| "dimensões inválidas da captura".to_string())?;
    let frame = image::Frame::new(buffer);
    let frames = smallvec::SmallVec::from_elem(frame, 1);
    Ok(Arc::new(RenderImage::new(frames)))
}

impl SpecRustApp {
    fn new(startup: Startup) -> Self {
        let settings = app_config::load_settings();
        let platform = capture::detect_runtime_platform();
        let mut app = Self {
            settings,
            page: Page::Launch,
            image: None,
            status: None,
            error: None,
            platform,
            ocr_text: None,
            ocr_running: false,
        };
        match startup {
            Startup::Dialog => {}
            Startup::AutoCapture(grab_mode) => app.do_capture(grab_mode),
            Startup::EditExisting(path) => match export::load_image_file(&path) {
                Ok(loaded) => {
                    match render_image_from_rgba(loaded.width, loaded.height, &loaded.rgba) {
                        Ok(render) => {
                            app.image = Some(DisplayedImage {
                                width: loaded.width,
                                height: loaded.height,
                                rgba: loaded.rgba,
                                render,
                                title: loaded.title,
                            });
                            app.page = Page::Viewer;
                            app.ocr_text = None;
                            app.status = Some(format!("Aberto: {}", path.display()));
                        }
                        Err(error) => app.error = Some(error),
                    }
                }
                Err(error) => app.error = Some(format!("Falha ao abrir imagem: {error}")),
            },
        }
        app
    }

    fn do_capture(&mut self, grab_mode: i32) {
        let pointer = self.settings.gui.include_pointer;
        let decorations = self.settings.gui.include_decorations;
        let shadow = self.settings.gui.include_shadow;
        let result: Result<CaptureFrame, _> =
            capture::capture(grab_mode, pointer, decorations, shadow);
        match result {
            Ok(frame) => match render_image_from_rgba(frame.width, frame.height, &frame.rgba) {
                Ok(render) => {
                    let title = frame.title.clone();
                    self.image = Some(DisplayedImage {
                        width: frame.width,
                        height: frame.height,
                        rgba: frame.rgba,
                        render,
                        title,
                    });
                    self.page = Page::Viewer;
                    self.error = None;
                    self.ocr_text = None;
                    self.ocr_running = false;
                    self.status = Some(format!(
                        "Capturado via {} ({}x{} @ {}x)",
                        frame.backend, frame.width, frame.height, frame.scale
                    ));
                }
                Err(error) => self.error = Some(error),
            },
            Err(error) => self.error = Some(format!("Falha na captura: {error}")),
        }
    }

    fn on_capture(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let mode = grab_mode_for_capture_mode(self.settings.gui.capture_mode);
        self.do_capture(mode);
        cx.notify();
    }

    fn on_capture_fullscreen(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.do_capture(capture::GRAB_ALL_SCREENS);
        cx.notify();
    }

    fn on_open_settings(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Settings;
        cx.notify();
    }

    fn on_back(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.page = if self.image.is_some() {
            Page::Viewer
        } else {
            Page::Launch
        };
        cx.notify();
    }

    fn on_close_viewer(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.image = None;
        self.page = Page::Launch;
        self.status = None;
        self.error = None;
        self.ocr_text = None;
        self.ocr_running = false;
        cx.notify();
    }

    fn on_run_ocr(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.ocr_running {
            return;
        }
        let Some(image) = self.image.as_ref() else {
            self.error = Some("Nenhuma imagem para OCR".to_string());
            cx.notify();
            return;
        };
        let rgba = image.rgba.clone();
        let width = image.width;
        let height = image.height;
        let languages = self.settings.general.ocr_languages.clone();
        self.ocr_running = true;
        self.ocr_text = None;
        self.error = None;
        self.status = Some(format!(
            "Executando OCR (idiomas: {})…",
            languages.join(", ")
        ));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::ocr::recognize_rgba(&rgba, width, height, &languages) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.ocr_running = false;
                match result {
                    Ok((text, active)) => {
                        app.error = None;
                        if text.is_empty() {
                            app.ocr_text = Some(String::new());
                            app.status =
                                Some(format!("OCR ({}) não reconheceu texto", active.join("+")));
                        } else {
                            app.ocr_text = Some(text);
                            app.status = Some(format!("OCR concluído ({})", active.join("+")));
                        }
                    }
                    Err(error) => {
                        app.ocr_text = None;
                        app.status = None;
                        app.error = Some(format!("Falha no OCR: {error}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn on_copy_ocr(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.ocr_text.clone() else {
            return;
        };
        if text.is_empty() {
            self.error = Some("Nenhum texto reconhecido para copiar".to_string());
            cx.notify();
            return;
        }
        match crate::clipboard::copy_text(&text) {
            Ok(()) => {
                self.error = None;
                self.status = Some("Texto do OCR copiado".to_string());
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao copiar texto: {error}"));
            }
        }
        cx.notify();
    }

    fn on_close_ocr(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.ocr_text = None;
        cx.notify();
    }

    fn ocr_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.ocr_text.clone().unwrap_or_default();
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(if self.ocr_running {
                        "OCR em andamento…"
                    } else {
                        "Texto reconhecido (OCR)"
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .id("ocr-copy")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x2563eb))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x1d4ed8)))
                            .on_click(cx.listener(Self::on_copy_ocr))
                            .child("Copiar texto"),
                    )
                    .child(
                        div()
                            .id("ocr-close")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x2a2f38))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x3a414d)))
                            .on_click(cx.listener(Self::on_close_ocr))
                            .child("Fechar"),
                    ),
            );
        let body_text = if self.ocr_running {
            "Aguardando o Tesseract…".to_string()
        } else if text.is_empty() {
            "Nenhum texto reconhecido.".to_string()
        } else {
            text
        };
        div()
            .w_full()
            .max_h(px(190.0))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .bg(rgb(0x171a20))
            .border_t_1()
            .border_color(rgb(0x2b2f36))
            .child(header)
            .child(
                div()
                    .id("ocr-text")
                    .flex_1()
                    .overflow_y_scroll()
                    .text_sm()
                    .text_color(rgb(0xd7dae0))
                    .child(body_text),
            )
    }

    fn on_save(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(image) = self.image.as_ref() else {
            self.error = Some("Nenhuma imagem para salvar".to_string());
            cx.notify();
            return;
        };
        match export::save_image(&image.rgba, image.width, image.height, &self.settings, None) {
            Ok(path) => {
                self.status = Some(format!("Salvo em {}", path.display()));
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
    }

    fn on_quit(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        cx.quit();
    }

    fn launch_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let backend = self
            .platform
            .kwin_backend
            .map(|backend| format!("KWin {backend}"))
            .unwrap_or_else(|| self.platform.platform.class_name().to_string());
        let mode = self.settings.gui.capture_mode;
        let mode_label = match mode {
            CaptureMode::RectangularRegion => "Região retangular",
            CaptureMode::AllScreens | CaptureMode::FullScreen => "Todas as telas",
            CaptureMode::AllScreensScaled => "Todas as telas (escalada)",
            CaptureMode::CurrentScreen => "Tela atual",
            CaptureMode::ActiveWindow => "Janela ativa",
            CaptureMode::WindowUnderCursor => "Janela sob o cursor",
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .p_6()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("SpecRust"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x9aa0a6))
                    .child(i18n::tr("Screenshot and screen recording utility")),
            )
            .child(div().text_xs().text_color(rgb(0x8ab4f8)).child(format!(
                "backend={} wayland={} x11={} modo={}",
                backend, self.platform.is_wayland, self.platform.is_x11, mode_label
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(
                        div()
                            .id("launch-capture")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x2563eb))
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x1d4ed8)))
                            .on_click(cx.listener(Self::on_capture))
                            .child(i18n::tr("Take a new Screenshot")),
                    )
                    .child(
                        div()
                            .id("launch-fullscreen")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x2a2f38))
                            .text_color(rgb(0xe8eaed))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x3a414d)))
                            .on_click(cx.listener(Self::on_capture_fullscreen))
                            .child("Tela inteira"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(
                        div()
                            .id("launch-settings")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x2a2f38))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x3a414d)))
                            .on_click(cx.listener(Self::on_open_settings))
                            .child(i18n::tr("Configure SpecRust…")),
                    )
                    .child(
                        div()
                            .id("launch-quit")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x2a2f38))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x3a414d)))
                            .on_click(cx.listener(Self::on_quit))
                            .child(i18n::tr("Quit")),
                    ),
            )
    }

    fn viewer_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let image = self.image.as_ref();
        let info = image
            .map(|image| format!("{} • {}×{} px", image.title, image.width, image.height))
            .unwrap_or_default();
        let image_element = match image {
            Some(image) => img(ImageSource::Render(image.render.clone()))
                .size_full()
                .object_fit(ObjectFit::Contain),
            None => img(ImageSource::Render(Arc::new(RenderImage::new(
                smallvec::SmallVec::new(),
            ))))
            .size_full()
            .object_fit(ObjectFit::Contain),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_2()
                    .bg(rgb(0x1a1d23))
                    .child(div().text_sm().text_color(rgb(0x9aa0a6)).child(info))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .id("viewer-save")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(0x2563eb))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x1d4ed8)))
                                    .on_click(cx.listener(Self::on_save))
                                    .child(i18n::tr("Save")),
                            )
                            .child(
                                div()
                                    .id("viewer-ocr")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(if self.ocr_running {
                                        rgb(0x3a414d)
                                    } else {
                                        rgb(0x2a2f38)
                                    })
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x3a414d)))
                                    .on_click(cx.listener(Self::on_run_ocr))
                                    .child(if self.ocr_running {
                                        "OCR…"
                                    } else {
                                        "Extrair texto (OCR)"
                                    }),
                            )
                            .child(
                                div()
                                    .id("viewer-close")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(0x2a2f38))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x3a414d)))
                                    .on_click(cx.listener(Self::on_close_viewer))
                                    .child(i18n::tr("Close")),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(0x0c0e12))
                    .overflow_hidden()
                    .child(image_element),
            )
            .when(self.ocr_running || self.ocr_text.is_some(), |element| {
                element.child(self.ocr_panel(cx))
            })
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = &self.settings;
        let rows = vec![
            (
                "Modo de captura",
                format!("{:?}", settings.gui.capture_mode),
            ),
            (
                "Local de salvamento",
                settings.image_save.image_save_location.clone(),
            ),
            (
                "Formato preferido",
                settings.image_save.preferred_image_format.clone(),
            ),
            (
                "Template de nome",
                settings.image_save.image_filename_template.clone(),
            ),
            (
                "Salvar automaticamente",
                settings.general.auto_save_image.to_string(),
            ),
            ("Incluir ponteiro", settings.gui.include_pointer.to_string()),
            (
                "Incluir decorações",
                settings.gui.include_decorations.to_string(),
            ),
            ("Idiomas OCR", settings.general.ocr_languages.join(", ")),
        ];
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_6()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(i18n::tr("Configure SpecRust…")),
                    )
                    .child(
                        div()
                            .id("settings-back")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x2a2f38))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x3a414d)))
                            .on_click(cx.listener(Self::on_back))
                            .child(i18n::tr("Back")),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0x9aa0a6))
                    .child(format!("Arquivo: {}", app_config::config_path().display())),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(rows.into_iter().map(|(label, value)| {
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .gap_6()
                            .border_b_1()
                            .border_color(rgb(0x252a33))
                            .pb_1()
                            .child(div().text_sm().text_color(rgb(0x9aa0a6)).child(label))
                            .child(div().text_sm().child(value))
                    })),
            )
    }
}

impl Render for SpecRustApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_4()
            .py_2()
            .bg(rgb(0x181a1f))
            .border_b_1()
            .border_color(rgb(0x2b2f36))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child(format!("SpecRust {}", specrust_cli::APP_VERSION)),
            )
            .child(div().text_xs().text_color(rgb(0x9aa0a6)).child(format!(
                "{} • GPUI/Rust",
                self.platform.platform.class_name()
            )));

        let body = match self.page {
            Page::Launch => self.launch_page(cx).into_any_element(),
            Page::Viewer => self.viewer_page(cx).into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
        };

        let message = self
            .error
            .clone()
            .or_else(|| self.status.clone())
            .unwrap_or_default();
        let message_color = if self.error.is_some() {
            rgb(0xf28b82)
        } else {
            rgb(0x81c995)
        };
        let footer = div()
            .w_full()
            .px_4()
            .py_2()
            .bg(rgb(0x181a1f))
            .border_t_1()
            .border_color(rgb(0x2b2f36))
            .text_xs()
            .text_color(message_color)
            .when(!message.is_empty(), |element| element.child(message));

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x111317))
            .text_color(rgb(0xe8eaed))
            .child(header)
            .child(div().flex_1().w_full().child(body))
            .child(footer)
    }
}

pub fn run_gui(startup: Startup, probe_timeout_ms: Option<u64>) {
    application().run(move |cx: &mut App| {
        let view = SpecRustApp::new(startup);
        let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| cx.new(|_| view))
            .detach_and_log_err(cx);
        cx.activate(true);
        if let Some(ms) = probe_timeout_ms {
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
}
