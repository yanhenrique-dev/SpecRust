//! Configuração `specrustrc` em Rust puro (porta do módulo Qt para GPUI).
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use specrust_config::settings::path_to_file_url;
use specrust_config::{DefaultLocations, Settings, SettingsStore};

enum StoreSlot {
    Ready(Box<SettingsStore>),
    /// Arquivo existente mas ilegível (EACCES, diretório no lugar do arquivo,
    /// etc.): nunca gravar defaults sobre ele.
    ReadError(String),
}

thread_local! {
    static STORE: RefCell<Option<StoreSlot>> = const { RefCell::new(None) };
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

fn ensure_slot(cell: &RefCell<Option<StoreSlot>>) {
    let mut slot = cell.borrow_mut();
    if slot.is_none() {
        let path = config_path();
        let locations = DefaultLocations::from_env();
        let state = match SettingsStore::open(&path, locations) {
            Ok(store) => StoreSlot::Ready(Box::new(store)),
            Err(error) => StoreSlot::ReadError(error.to_string()),
        };
        *slot = Some(state);
    }
}

/// Erro de leitura do `specrustrc` existente (`None` quando ausente/legível).
pub fn config_load_error() -> Option<String> {
    STORE.with(|cell| {
        ensure_slot(cell);
        match cell.borrow().as_ref() {
            Some(StoreSlot::ReadError(error)) => Some(error.clone()),
            _ => None,
        }
    })
}

/// Acesso ao store; retorna erro claro quando o arquivo existe mas não pôde
/// ser lido, sem jamais criar um store sem caminho para salvar defaults.
pub fn with_store<R>(f: impl FnOnce(&mut SettingsStore) -> R) -> Result<R, String> {
    STORE.with(|cell| {
        ensure_slot(cell);
        let mut slot = cell.borrow_mut();
        match slot.as_mut() {
            Some(StoreSlot::Ready(store)) => Ok(f(store)),
            Some(StoreSlot::ReadError(error)) => Err(format!("configuração ilegível: {error}")),
            None => Err("configuração não inicializada".to_string()),
        }
    })
}

pub fn load_settings() -> Settings {
    with_store(|store| store.settings().clone())
        .unwrap_or_else(|_| Settings::defaults(&DefaultLocations::from_env()))
}

pub fn save_settings() -> Result<(), String> {
    with_store(|store| store.save().map_err(|error| error.to_string()))?
}

/// Salva mutações feitas por `with_store` e atualiza o cache da thread.
pub fn update_settings(mutate: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    with_store(|store| {
        mutate(store.settings_mut());
        store.save().map_err(|error| error.to_string())?;
        Ok(store.settings().clone())
    })?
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
    use specrust_config::DefaultLocations;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn temp_base(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "specrust-config-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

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
    fn missing_file_yields_defaults_and_saves_but_directory_path_is_readonly_error() {
        let base = temp_base("missing");
        std::fs::create_dir_all(&base).unwrap();
        let locations = DefaultLocations::new("/tmp/Pictures", "/tmp/Videos");
        let missing = base.join("specrustrc");
        STORE.with(|cell| {
            *cell.borrow_mut() = Some(StoreSlot::Ready(Box::new(
                SettingsStore::open(&missing, locations.clone()).unwrap(),
            )));
        });
        assert_eq!(config_load_error(), None);
        assert_eq!(save_settings(), Ok(()));
        assert!(missing.exists());

        // Diretório no lugar do arquivo: erro de leitura estável mesmo como root.
        let as_dir = base.join("as-directory");
        std::fs::create_dir_all(&as_dir).unwrap();
        let error = SettingsStore::open(&as_dir, locations.clone()).unwrap_err();
        STORE.with(|cell| {
            *cell.borrow_mut() = Some(StoreSlot::ReadError(error.to_string()));
        });
        let exposed = config_load_error().unwrap();
        assert!(exposed.contains(&as_dir.display().to_string()), "{exposed}");
        assert!(save_settings().is_err());
        assert!(update_settings(|_| {}).is_err());
        assert!(std::fs::read_dir(&as_dir).unwrap().next().is_none());
        // Não gravou defaults nem tocou no caminho.
        assert!(!as_dir.join("specrustrc").exists());

        STORE.with(|cell| *cell.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn existing_unknown_keys_are_preserved_after_load_and_save() {
        let base = temp_base("unknown");
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("specrustrc");
        std::fs::write(
            &path,
            "[General]\nlaunchAction=UseLastUsedCaptureMode\n[Annotations]\nlastTool=Highlighter\n[UnknownGroup]\ncustomKey=keep-me\n",
        )
        .unwrap();
        let mut store =
            SettingsStore::open(&path, DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"))
                .unwrap();
        assert_eq!(
            store.settings().general.launch_action,
            specrust_config::LaunchAction::UseLastUsedCaptureMode
        );
        store.settings_mut().general.launch_action =
            specrust_config::LaunchAction::TakeFullscreenScreenshot;
        store.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("customKey=keep-me"));
        assert!(text.contains("lastTool=Highlighter"));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(&base);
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
