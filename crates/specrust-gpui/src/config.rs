//! Configuração `specrustrc` em Rust puro (porta do módulo Qt para GPUI).
use std::cell::RefCell;
use std::path::PathBuf;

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

#[cfg(test)]
mod tests {
    use super::*;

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
