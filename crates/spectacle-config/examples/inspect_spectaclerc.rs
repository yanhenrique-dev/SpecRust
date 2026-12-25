//! Ferramenta de inspeção (somente leitura) para validar que o parser entende
//! um `spectaclerc` real sem imprimir caminhos ou dados pessoais.
//! Uso: cargo run -p spectacle-config --example inspect_spectaclerc -- [arquivo]

use spectacle_config::{KConfigFile, Settings, SettingsStore};

fn main() {
    let path = std::env::args()
        .nth(1)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| std::path::PathBuf::from(h).join(".config/spectaclerc"))
                .map(|p| p.to_string_lossy().into_owned())
        })
        .expect("informe o caminho do spectaclerc");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("não foi possível ler {path}: {error}");
            std::process::exit(1);
        }
    };
    let locations = spectacle_config::DefaultLocations::from_env();
    if let Ok(store) = SettingsStore::open(&path, locations.clone()) {
        let s: &Settings = store.settings();
        println!("file={path}");
        let parsed = KConfigFile::parse(&text);
        println!("groups={:?}", parsed.group_names().collect::<Vec<_>>());
        println!(
            "total_keys={}",
            parsed.group("Annotations").map_or(0, |g| g.len())
                + parsed.group("General").map_or(0, |g| g.len())
                + parsed.group("GuiConfig").map_or(0, |g| g.len())
                + parsed.group("ImageSave").map_or(0, |g| g.len())
                + parsed.group("VideoSave").map_or(0, |g| g.len())
                + parsed.group("ViewerWindow").map_or(0, |g| g.len())
        );
        println!("general.auto_save_image={}", s.general.auto_save_image);
        println!("general.clipboard_group={:?}", s.general.clipboard_group);
        println!("general.ocr_languages={:?}", s.general.ocr_languages);
        println!("gui.include_shadow={}", s.gui.include_shadow);
        println!(
            "gui.quit_after_save_copy_export={}",
            s.gui.quit_after_save_copy_export
        );
        println!(
            "gui.video_record_system_audio={}",
            s.gui.video_record_system_audio
        );
        println!(
            "image.preferred_image_format={}",
            s.image_save.preferred_image_format
        );
        println!(
            "image.filename_template={:?}",
            s.image_save.image_filename_template
        );
        println!(
            "image.compression_quality={}",
            s.image_save.image_compression_quality
        );
        println!(
            "video.preferred_video_format={:?}",
            s.video_save.preferred_video_format
        );
        println!(
            "video.filename_template={:?}",
            s.video_save.video_filename_template
        );
        println!(
            "image.location_is_file_url={}",
            s.image_save.image_save_location.starts_with("file://")
        );
        println!(
            "video.location_is_file_url={}",
            s.video_save.video_save_location.starts_with("file://")
        );
        println!(
            "annotations_group_preserved={}",
            parsed.group("Annotations").is_some()
        );
        println!(
            "viewer_window_group_preserved={}",
            parsed.group("ViewerWindow").is_some()
        );
    }
}
