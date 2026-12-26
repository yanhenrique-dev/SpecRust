//! PKG-11: grava um `spectaclerc` pelo parser/escritor Rust (SettingsStore)
//! para o probe de rollback verificar que o C++ 6.8.x/KConfig lê o mesmo arquivo.
use spectacle_config::{CaptureMode, DefaultLocations, SettingsStore};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("uso: rollback_config_probe <caminho-spectaclerc>");
    let locations = DefaultLocations::from_env();
    let mut store = SettingsStore::open(&path, locations).expect("abrir store");
    {
        let settings = store.settings_mut();
        settings.general.auto_save_image = true;
        settings.gui.capture_delay = 1.5;
        settings.gui.capture_mode = CaptureMode::ActiveWindow;
        settings.image_save.image_filename_template = "Rollback_<yyyy><MM><dd>".to_string();
    }
    store.save().expect("salvar store");
    println!("rust_config_written={path}");
}
