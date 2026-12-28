//! Notificações desktop via `notify-rust` (D-Bus `org.freedesktop.Notifications`),
//! sem KNotification/Qt. Falhas são apenas reportadas ao chamador.

pub fn notify(title: &str, body: &str) -> Result<(), String> {
    notify_rust::Notification::new()
        .appname("SpecRust")
        .summary(title)
        .body(body)
        .icon("specrust")
        .timeout(notify_rust::Timeout::Milliseconds(4000))
        .show()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_returns_clean_error_without_session_bus() {
        // Sem barramento de sessão o envio falha com erro descritivo, sem panic.
        if let Err(error) = notify("SpecRust", "teste") {
            assert!(!error.is_empty());
        }
    }
}
