//! Diálogos nativos do desktop via xdg-desktop-portal
//! (`org.freedesktop.portal.FileChooser`), sem QFileDialog/Qt.
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::NonNull;

use ashpd::WindowIdentifier;
use ashpd::desktop::file_chooser::{FileFilter, SaveFileRequest, SelectedFiles};
use raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle,
};
use specrust_config::Settings;
use specrust_config::settings::file_url_to_path;

/// Formatos de imagem suportados pelo encoder do GPUI, coerentes com
/// `IMAGE_FORMATS` e `export::image_format_for`.
pub const SUPPORTED_IMAGE_FORMATS: [(&str, &str); 7] = [
    ("png", "image/png"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("bmp", "image/bmp"),
    ("tiff", "image/tiff"),
    ("ico", "image/x-icon"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveDialogOptions {
    pub title: String,
    pub current_name: Option<String>,
    pub current_folder: Option<PathBuf>,
}

/// Opções puras do diálogo "Salvar como", testáveis sem portal/display.
pub fn image_save_dialog_options(
    current_name: Option<&str>,
    current_folder: Option<PathBuf>,
) -> SaveDialogOptions {
    SaveDialogOptions {
        title: "Salvar captura como".to_string(),
        current_name: current_name.map(str::to_owned),
        current_folder,
    }
}

fn folder_from_location_url(url: &str) -> Option<PathBuf> {
    if url.trim().is_empty() {
        return None;
    }
    let path = file_url_to_path(url);
    if path.as_os_str().is_empty() || !path.is_absolute() {
        return None;
    }
    if url.ends_with('/') || path.is_dir() {
        return Some(path);
    }
    let parent = path.parent()?;
    if parent.as_os_str().is_empty() {
        None
    } else {
        Some(parent.to_path_buf())
    }
}

/// Pasta inicial do diálogo: `lastImageSaveAsLocation`, senão a pasta de
/// `lastImageSaveLocation`, senão `imageSaveLocation`.
pub fn dialog_current_folder(settings: &Settings) -> Option<PathBuf> {
    [
        &settings.image_save.last_image_save_as_location,
        &settings.image_save.last_image_save_location,
        &settings.image_save.image_save_location,
    ]
    .iter()
    .find_map(|url| folder_from_location_url(url))
}

/// Filtros do portal: todos os 7 formatos suportados + "Todos os arquivos".
pub fn image_file_filters() -> Vec<FileFilter> {
    let mut filter = FileFilter::new("Imagens");
    for (_ext, mimetype) in SUPPORTED_IMAGE_FORMATS {
        filter = filter.mimetype(mimetype);
    }
    vec![filter, FileFilter::new("Todos os arquivos").glob("*")]
}

/// Constrói o request do portal com todos os formatos suportados e, quando
/// disponível, a janela pai (`WindowIdentifier`).
pub fn build_save_file_request(
    options: &SaveDialogOptions,
    identifier: Option<WindowIdentifier>,
) -> Result<SaveFileRequest, String> {
    let mut request = SelectedFiles::save_file()
        .identifier(identifier)
        .title(options.title.as_str())
        .accept_label("Salvar")
        .modal(true)
        .filters(image_file_filters());
    if let Some(name) = options.current_name.as_deref() {
        request = request.current_name(name);
    }
    if let Some(folder) = options.current_folder.as_deref() {
        request = request
            .current_folder(folder)
            .map_err(|error| format!("pasta inicial inválida no diálogo: {error}"))?;
    }
    Ok(request)
}

/// Handles nativos da janela GPUI em forma `Send` (sem ponteiros não-Send de
/// backends não-Linux), copiáveis para a thread do portal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawWindowHandles {
    X11 { xid: u64 },
    Wayland { surface: usize, display: usize },
}

/// Extrai handles nativos da janela GPUI sem bloquear a thread da UI.
pub fn raw_window_handles(window: &gpui::Window) -> Option<RawWindowHandles> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let display = HasDisplayHandle::display_handle(window).ok()?;
    match (handle.as_raw(), display.as_raw()) {
        (RawWindowHandle::Xlib(x), _) => Some(RawWindowHandles::X11 { xid: x.window }),
        (RawWindowHandle::Xcb(x), _) => Some(RawWindowHandles::X11 {
            xid: x.window.get() as u64,
        }),
        (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => {
            Some(RawWindowHandles::Wayland {
                surface: w.surface.as_ptr() as usize,
                display: d.display.as_ptr() as usize,
            })
        }
        _ => None,
    }
}

/// Converte os handles em `WindowIdentifier` do portal (X11 via XID, Wayland
/// via export `xdg-foreign`). Devolve `None` quando o backend não suporta,
/// fazendo o portal abrir sem pai (fallback documentado).
pub fn window_identifier_from_raw(handles: &RawWindowHandles) -> Option<WindowIdentifier> {
    match *handles {
        RawWindowHandles::X11 { xid } => Some(WindowIdentifier::from_xid(xid)),
        RawWindowHandles::Wayland { surface, display } => {
            let surface = NonNull::new(surface as *mut c_void)?;
            let display = NonNull::new(display as *mut c_void)?;
            let window = RawWindowHandle::Wayland(WaylandWindowHandle::new(surface));
            let display = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display));
            pollster::block_on(WindowIdentifier::from_raw_handle(&window, Some(&display)))
        }
    }
}

/// Executa o portal; **deve** ser chamado fora da thread da UI porque
/// `request.response()` aguarda o sinal de resposta do compositor.
pub fn save_file_dialog_with(
    options: &SaveDialogOptions,
    identifier: Option<WindowIdentifier>,
) -> Result<Option<PathBuf>, String> {
    let request = build_save_file_request(options, identifier)?;
    let request = pollster::block_on(request.send()).map_err(|error| error.to_string())?;
    let selected = request.response().map_err(|error| error.to_string())?;
    let Some(uri) = selected.uris().first() else {
        return Ok(None);
    };
    Ok(Some(file_uri_to_path(uri.as_str())))
}

/// Wrapper legado para chamadas síncronas de teste/ferramentas.
pub fn save_file_dialog(
    title: &str,
    current_name: Option<&str>,
) -> Result<Option<PathBuf>, String> {
    save_file_dialog_with(
        &SaveDialogOptions {
            title: title.to_string(),
            current_name: current_name.map(str::to_owned),
            current_folder: None,
        },
        None,
    )
}

/// Dispara o chooser em thread separada e entrega o resultado ao callback,
/// sem bloquear a chamada (a UI only aplica o resultado via `cx.update`).
pub fn dispatch_save_as_choice<F>(
    chooser: impl FnOnce() -> Result<Option<PathBuf>, String> + Send + 'static,
    on_result: F,
) -> std::thread::JoinHandle<()>
where
    F: FnOnce(Result<Option<PathBuf>, String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let result = chooser();
        on_result(result);
    })
}

/// Converte `file:///caminho%20com%20espacos.png` em `PathBuf`.
pub fn file_uri_to_path(uri: &str) -> PathBuf {
    let raw = uri.strip_prefix("file://").unwrap_or(uri);
    let raw = raw.strip_prefix("localhost").unwrap_or(raw);
    PathBuf::from(percent_decode(raw))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (
                (bytes[index + 1] as char).to_digit(16),
                (bytes[index + 2] as char).to_digit(16),
            )
        {
            out.push(((high << 4) | low) as u8);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use specrust_config::{DefaultLocations, KConfigFile};
    use std::sync::mpsc;
    use std::time::Duration;

    fn settings_with_locations(last_as: &str, last_save: &str, configured: &str) -> Settings {
        let mut settings = Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        );
        settings.image_save.last_image_save_as_location = last_as.to_string();
        settings.image_save.last_image_save_location = last_save.to_string();
        settings.image_save.image_save_location = configured.to_string();
        settings
    }

    #[test]
    fn decodes_file_uris_with_spaces_and_utf8() {
        assert_eq!(
            file_uri_to_path("file:///tmp/Minha%20Captura.png"),
            PathBuf::from("/tmp/Minha Captura.png")
        );
        assert_eq!(
            file_uri_to_path("file://localhost/home/u/Imagem%20%C3%A9.png"),
            PathBuf::from("/home/u/Imagem é.png")
        );
        assert_eq!(
            file_uri_to_path("/tmp/simples.png"),
            PathBuf::from("/tmp/simples.png")
        );
    }

    #[test]
    fn dialog_options_include_all_supported_formats() {
        assert_eq!(SUPPORTED_IMAGE_FORMATS.len(), 7);
        let options = image_save_dialog_options(Some("Shot.png"), Some(PathBuf::from("/tmp/a")));
        assert_eq!(options.title, "Salvar captura como");
        assert_eq!(options.current_name.as_deref(), Some("Shot.png"));
        assert_eq!(options.current_folder, Some(PathBuf::from("/tmp/a")));
        assert!(build_save_file_request(&options, None).is_ok());
        let filters = image_file_filters();
        assert_eq!(filters.len(), 2);
        let mimetypes = filters[0].mimetype_filters();
        for (_ext, mimetype) in SUPPORTED_IMAGE_FORMATS {
            assert!(
                mimetypes.contains(&mimetype),
                "falta {mimetype} nos filtros"
            );
        }
        assert_eq!(filters[1].pattern_filters(), vec!["*"]);
    }

    #[test]
    fn current_folder_prefers_last_save_as_then_last_save_then_configured() {
        let settings = settings_with_locations(
            "file:///tmp/ultimo-salvar-como/foto.png",
            "file:///tmp/ultimo-salvar/outra.png",
            "file:///tmp/configurado/",
        );
        assert_eq!(
            dialog_current_folder(&settings),
            Some(PathBuf::from("/tmp/ultimo-salvar-como"))
        );

        let settings = settings_with_locations(
            "",
            "file:///tmp/ultimo-salvar/outra.png",
            "file:///tmp/configurado/",
        );
        assert_eq!(
            dialog_current_folder(&settings),
            Some(PathBuf::from("/tmp/ultimo-salvar"))
        );

        let settings = settings_with_locations("", "", "file:///tmp/configurado/");
        assert_eq!(
            dialog_current_folder(&settings),
            Some(PathBuf::from("/tmp/configurado"))
        );

        let settings = settings_with_locations("file:///tmp/dir/", "", "file:///tmp/configurado/");
        assert_eq!(
            dialog_current_folder(&settings),
            Some(PathBuf::from("/tmp/dir"))
        );
    }

    #[test]
    fn slow_chooser_reports_through_callback_without_blocking_caller() {
        let (tx, rx) = mpsc::channel();
        let started = std::time::Instant::now();
        let handle = dispatch_save_as_choice(
            || {
                std::thread::sleep(std::time::Duration::from_millis(120));
                Ok(Some(PathBuf::from("/tmp/escolhido.png")))
            },
            move |result| {
                let _ = tx.send(result);
            },
        );
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "chooser bloqueou a chamada"
        );
        let outcome = rx.recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(outcome, Some(PathBuf::from("/tmp/escolhido.png")));
        handle.join().unwrap();
    }
}
