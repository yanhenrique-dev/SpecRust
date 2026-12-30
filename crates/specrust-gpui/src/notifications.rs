//! Notificações desktop via `notify-rust` (D-Bus `org.freedesktop.Notifications`),
//! sem KNotification/Qt. Falhas são apenas reportadas ao chamador.

use crate::identity;

/// Monta o payload sem tocar em D-Bus/display, para testes de regressão.
pub fn build_notification(
    title: &str,
    body: &str,
    icon_path: Option<&str>,
) -> notify_rust::Notification {
    let mut notification = notify_rust::Notification::new();
    notification
        .appname(identity::APP_NAME)
        .summary(title)
        .body(body)
        .icon(icon_path.unwrap_or(identity::ICON_NAME))
        .hint(notify_rust::Hint::DesktopEntry(identity::APP_ID.into()))
        .timeout(notify_rust::Timeout::Milliseconds(4000));
    if let Some(path) = icon_path {
        notification.hint(notify_rust::Hint::ImagePath(path.to_string()));
    }
    notification
}

pub fn notify(title: &str, body: &str) -> Result<(), String> {
    let icon_path =
        identity::notification_icon_base().and_then(
            |base| match identity::ensure_notification_icon(&base) {
                Ok(path) => Some(path.to_string_lossy().into_owned()),
                Err(error) => {
                    eprintln!("SpecRust: não foi possível preparar ícone de notificação: {error}");
                    None
                }
            },
        );
    build_notification(title, body, icon_path.as_deref())
        .show()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify_rust::Hint;

    #[test]
    fn payload_includes_desktop_entry_and_absolute_icon() {
        let icon = "/run/user/1000/specrust/specrust.png";
        let payload = build_notification("Captura salva", "specrust.png", Some(icon));
        assert_eq!(payload.appname, "SpecRust");
        assert_eq!(payload.summary, "Captura salva");
        assert_eq!(payload.body, "specrust.png");
        assert_eq!(payload.icon, icon);
        assert!(
            payload
                .hints
                .contains(&Hint::DesktopEntry("org.specrust.SpecRust".into()))
        );
        assert!(payload.hints.contains(&Hint::ImagePath(icon.into())));
    }

    #[test]
    fn payload_falls_back_to_theme_icon_name() {
        let payload = build_notification("SpecRust", "teste", None);
        assert_eq!(payload.icon, "specrust");
        assert!(
            payload
                .hints
                .contains(&Hint::DesktopEntry("org.specrust.SpecRust".into()))
        );
    }

    #[test]
    fn notify_returns_clean_error_without_session_bus() {
        // Sem barramento de sessão o envio falha com erro descritivo, sem panic.
        if let Err(error) = notify("SpecRust", "teste") {
            assert!(!error.is_empty());
        }
    }
}
