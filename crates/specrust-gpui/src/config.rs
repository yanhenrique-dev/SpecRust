//! Configuração `specrustrc` em Rust puro (porta do módulo Qt para GPUI).
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use specrust_config::settings::path_to_file_url;
use specrust_config::{DefaultLocations, Settings, SettingsStore};

thread_local! {
    static STORE: RefCell<Option<SettingsStore>> = const { RefCell::new(None) };
}

/// Caminho do `specrustrc`: `SPECRUST_CONFIG`, ou
/// `$XDG_CONFIG_HOME/specrustrc`, ou `$HOME/.config/specrustrc`.
pub fn config_path() -> PathBuf {
    config_path_from(
        std::env::var_os("SPECRUST_CONFIG"),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

fn config_path_from(
    override_path: Option<std::ffi::OsString>,
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> PathBuf {
    if let Some(path) = override_path {
        return PathBuf::from(path);
    }
    let home = home
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let config_home = xdg_config_home
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    config_home.join("specrustrc")
}

pub fn with_store<R>(f: impl FnOnce(&mut SettingsStore) -> R) -> R {
    STORE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let path = config_path();
            let locations = DefaultLocations::from_env();
            let store = SettingsStore::open(&path, locations.clone())
                .unwrap_or_else(|_| SettingsStore::from_text("", locations));
            *slot = Some(store);
        }
        f(slot.as_mut().expect("store inicializado"))
    })
}

pub fn load_settings() -> Settings {
    with_store(|store| store.settings().clone())
}

pub fn save_settings() -> Result<(), String> {
    with_store(|store| store.save().map_err(|error| error.to_string()))
}

/// Salva mutações feitas por `with_store` e atualiza o cache da thread.
pub fn update_settings(mutate: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    with_store(|store| {
        mutate(store.settings_mut());
        store.save().map_err(|error| error.to_string())?;
        Ok(store.settings().clone())
    })
}

/// Atualiza os locais lembrados de `specrustrc` (`lastImageSaveLocation`, e
/// `lastImageSaveAsLocation` quando `save_as`) como file URL do arquivo salvo.
pub fn apply_save_locations(settings: &mut Settings, saved_path: &Path, save_as: bool) {
    let url = path_to_file_url(saved_path);
    settings.image_save.last_image_save_location = url.clone();
    if save_as {
        settings.image_save.last_image_save_as_location = url;
    }
}

/// Persiste os locais lembrados e devolve o `Settings` atualizado.
pub fn record_save_location(saved_path: &Path, save_as: bool) -> Result<Settings, String> {
    update_settings(|settings| apply_save_locations(settings, saved_path, save_as))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_save_locations_persists_last_image_save_urls() {
        let path = std::env::temp_dir().join(format!(
            "specrust-config-save-locs-{}.rc",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let locations = DefaultLocations::new("/tmp/Pictures", "/tmp/Videos");
        let mut store = SettingsStore::open(&path, locations.clone()).unwrap();
        apply_save_locations(
            store.settings_mut(),
            Path::new("/tmp/Pictures/primeira.png"),
            false,
        );
        store.save().unwrap();
        let reloaded = SettingsStore::open(&path, locations.clone()).unwrap();
        assert_eq!(
            reloaded.settings().image_save.last_image_save_location,
            "file:///tmp/Pictures/primeira.png"
        );

        apply_save_locations(
            store.settings_mut(),
            Path::new("/tmp/Outra/segunda.png"),
            true,
        );
        store.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("lastImageSaveLocation=file:///tmp/Outra/segunda.png"));
        assert!(text.contains("lastImageSaveAsLocation=file:///tmp/Outra/segunda.png"));
        let reloaded = SettingsStore::open(&path, locations).unwrap();
        assert_eq!(
            reloaded.settings().image_save.last_image_save_as_location,
            "file:///tmp/Outra/segunda.png"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn config_path_prefers_override_then_xdg_then_home() {
        assert_eq!(
            config_path_from(
                Some("/tmp/x.rc".into()),
                Some("/xdg".into()),
                Some("/home/u".into())
            ),
            PathBuf::from("/tmp/x.rc")
        );
        assert_eq!(
            config_path_from(None, Some("/xdg".into()), Some("/home/u".into())),
            PathBuf::from("/xdg/specrustrc")
        );
        assert_eq!(
            config_path_from(None, None, Some("/home/u".into())),
            PathBuf::from("/home/u/.config/specrustrc")
        );
    }
}
