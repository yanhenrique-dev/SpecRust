//! Exportação local de imagens em Rust puro (substitui `QImageWriter`/`QSaveFile`).
use std::io::Cursor;
use std::path::{Path, PathBuf};

use chrono::{TimeZone, Utc};
use image::{DynamicImage, RgbaImage};
use specrust_config::Settings;
use specrust_config::settings::file_url_to_path;
use specrust_domain::EnglishDateTimeFormatter;
use specrust_export::{
    ImageFormat, autosave_filename, ensure_location_exists, write_local_file_atomic,
};

use crate::capture::CaptureFrame;

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub title: String,
}

pub fn load_image_file(path: &Path) -> Result<LoadedImage, String> {
    let decoded = image::open(path).map_err(|error| error.to_string())?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let title = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    Ok(LoadedImage {
        width,
        height,
        rgba: rgba.into_raw(),
        title,
    })
}

fn supported_image_format(format: ImageFormat) -> Option<image::ImageFormat> {
    match format {
        ImageFormat::Png => Some(image::ImageFormat::Png),
        ImageFormat::Jpeg => Some(image::ImageFormat::Jpeg),
        ImageFormat::WebP => Some(image::ImageFormat::WebP),
        ImageFormat::Gif => Some(image::ImageFormat::Gif),
        ImageFormat::Tiff => Some(image::ImageFormat::Tiff),
        ImageFormat::Bmp => Some(image::ImageFormat::Bmp),
        ImageFormat::Ico => Some(image::ImageFormat::Ico),
        _ => None,
    }
}

/// Valida que o caminho tem formato suportado pelo encoder, com erro claro.
pub fn validate_image_format_for_path(
    path: &Path,
    settings: &Settings,
) -> Result<image::ImageFormat, String> {
    image_format_for(path, settings)
}

fn image_format_for(path: &Path, settings: &Settings) -> Result<image::ImageFormat, String> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())
        .unwrap_or_else(|| settings.image_save.preferred_image_format.clone());
    let format = ImageFormat::from_path(path)
        .or_else(|| ImageFormat::from_name(&settings.image_save.preferred_image_format))
        .ok_or_else(|| {
            format!(
                "formato de imagem não suportado para {}: {extension}",
                path.display()
            )
        })?;
    supported_image_format(format).ok_or_else(|| {
        format!(
            "formato de imagem ainda não suportado no GPUI para {}: {}",
            path.display(),
            format.qt_format()
        )
    })
}

/// Garante uma extensão reconhecida pelo encoder sem alterar extensões já
/// válidas; usa `preferredImageFormat` quando ausente ou desconhecida.
pub fn ensure_image_extension(path: &Path, settings: &Settings) -> PathBuf {
    if ImageFormat::from_path(path)
        .and_then(supported_image_format)
        .is_some()
    {
        return path.to_path_buf();
    }
    let preferred = settings.image_save.preferred_image_format.to_lowercase();
    let ext = ImageFormat::from_name(&preferred)
        .and_then(supported_image_format)
        .map(|_| preferred)
        .unwrap_or_else(|| "png".to_string());
    let mut os = path.as_os_str().to_os_string();
    os.push(".");
    os.push(ext);
    PathBuf::from(os)
}

pub fn encode_image(
    rgba: &[u8],
    width: u32,
    height: u32,
    format: image::ImageFormat,
) -> Result<Vec<u8>, String> {
    let buffer = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "dimensões inválidas para a imagem".to_string())?;
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(buffer)
        .write_to(&mut Cursor::new(&mut bytes), format)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

pub fn autosave_path(settings: &Settings) -> Result<PathBuf, String> {
    let base_dir = ensure_location_exists(&settings.image_save.image_save_location)
        .map_err(|error| error.to_string())?;
    let timestamp = Utc
        .timestamp_millis_opt(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0),
        )
        .single();
    let mut list_files = |dir: &Path| -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(|entry| {
                        Some(entry.ok()?.file_name().to_string_lossy().into_owned())
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut exists = |path: &Path| path.exists();
    let path = autosave_filename(
        &base_dir,
        &settings.image_save.image_filename_template,
        timestamp,
        None,
        &settings.image_save.preferred_image_format,
        &EnglishDateTimeFormatter,
        &mut list_files,
        &mut exists,
    );
    Ok(path)
}

/// Salva a imagem em `explicit_path` ou no caminho de autosave configurado.
pub fn save_image(
    rgba: &[u8],
    width: u32,
    height: u32,
    settings: &Settings,
    explicit_path: Option<&Path>,
) -> Result<PathBuf, String> {
    let path = match explicit_path {
        Some(path) => path.to_path_buf(),
        None => autosave_path(settings)?,
    };
    let format = image_format_for(&path, settings)?;
    let bytes = encode_image(rgba, width, height, format)?;
    write_local_file_atomic(&path, &bytes).map_err(|error| error.to_string())?;
    Ok(path)
}

pub fn save_capture(
    frame: &CaptureFrame,
    settings: &Settings,
    explicit_path: Option<&Path>,
) -> Result<PathBuf, String> {
    save_image(
        &frame.rgba,
        frame.width,
        frame.height,
        settings,
        explicit_path,
    )
}

/// Converte um valor de `--output` (URL file:// ou caminho) em `PathBuf`.
pub fn output_argument_path(value: &str) -> PathBuf {
    if value.starts_with("file://") {
        file_url_to_path(value)
    } else {
        PathBuf::from(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use specrust_config::DefaultLocations;
    use specrust_domain::CaptureMode;

    fn tiny_frame() -> CaptureFrame {
        CaptureFrame {
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
            width: 2,
            height: 2,
            scale: 1.0,
            title: "teste".to_string(),
            backend: "fake",
            logical_x: 0.0,
            logical_y: 0.0,
            screen: None,
            sub_geometries: Vec::new(),
        }
    }

    #[test]
    fn saves_png_atomically_and_reloads_pixels() {
        let dir = std::env::temp_dir().join(format!("specrust-gpui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = Settings::defaults(&DefaultLocations::new(&dir, &dir));
        let path = dir.join("capture.png");
        let saved = save_capture(&tiny_frame(), &settings, Some(&path)).unwrap();
        assert_eq!(saved, path);
        let loaded = load_image_file(&path).unwrap();
        assert_eq!((loaded.width, loaded.height), (2, 2));
        assert_eq!(loaded.rgba[0..4], [255, 0, 0, 255]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn autosave_uses_configured_location_and_template() {
        let dir =
            std::env::temp_dir().join(format!("specrust-gpui-autosave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut settings = Settings::defaults(&DefaultLocations::new(&dir, &dir));
        settings.gui.capture_mode = CaptureMode::AllScreens;
        settings.image_save.image_filename_template = "Shot_<yyyy><MM><dd>".to_string();
        let path = autosave_path(&settings).unwrap();
        assert!(path.starts_with(dir.join("Screenshots")));
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Shot_")
        );
        assert!(path.extension().unwrap().eq_ignore_ascii_case("png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explicit_path_overwrites_without_touching_autosave() {
        let dir =
            std::env::temp_dir().join(format!("specrust-gpui-overwrite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = Settings::defaults(&DefaultLocations::new(&dir, &dir));
        let autosave_dir = dir.join("Screenshots");
        std::fs::create_dir_all(&autosave_dir).unwrap();
        let path = dir.join("escolhido.png");
        std::fs::write(&path, b"antigo").unwrap();

        let saved = save_image(
            &[9, 9, 9, 255, 9, 9, 9, 255, 9, 9, 9, 255, 9, 9, 9, 255],
            2,
            2,
            &settings,
            Some(&path),
        )
        .unwrap();
        assert_eq!(saved, path);
        assert_eq!(load_image_file(&path).unwrap().rgba[0..4], [9, 9, 9, 255]);
        assert!(
            std::fs::read_dir(&autosave_dir).unwrap().next().is_none(),
            "não deve criar autosave ao salvar em caminho explícito"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extension_normalization_preserves_known_and_appends_preferred() {
        let settings = Settings::defaults(&DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"));
        assert_eq!(
            ensure_image_extension(Path::new("/tmp/foto.png"), &settings),
            PathBuf::from("/tmp/foto.png")
        );
        assert_eq!(
            ensure_image_extension(Path::new("/tmp/foto.JPEG"), &settings),
            PathBuf::from("/tmp/foto.JPEG")
        );
        assert_eq!(
            ensure_image_extension(Path::new("/tmp/foto.bmp"), &settings),
            PathBuf::from("/tmp/foto.bmp")
        );
        assert_eq!(
            ensure_image_extension(Path::new("/tmp/foto"), &settings),
            PathBuf::from("/tmp/foto.png")
        );
        assert_eq!(
            ensure_image_extension(Path::new("/tmp/foto.xyz"), &settings),
            PathBuf::from("/tmp/foto.xyz.png")
        );
    }

    #[test]
    fn output_argument_accepts_file_url_and_plain_path() {
        assert_eq!(
            output_argument_path("file:///tmp/a.png"),
            PathBuf::from("/tmp/a.png")
        );
        assert_eq!(
            output_argument_path("/tmp/b.png"),
            PathBuf::from("/tmp/b.png")
        );
    }
}
