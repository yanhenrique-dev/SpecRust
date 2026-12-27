#pragma once

#include <QString>
#include <QStringList>
#include <QVariant>

// Ponte C++ do OCR (F6): worker Tesseract em thread persistente, timer de
// timeout de 30 s e callback para o SpectacleCore Rust; notificação
// `ocrTextExtracted` com ação "Open in Text Editor".

bool spectacle_qt_ocr_engine_available();
QString spectacle_qt_ocr_datapath();

// Ciclo de vida do worker (chamado pelo SpectacleCore.initialize).
void spectacle_qt_ocr_init(const QStringList &configured_languages);
void spectacle_qt_ocr_set_languages(const QStringList &languages);
void spectacle_qt_ocr_process_image(const QVariant &image, const QStringList &languages);
void spectacle_qt_ocr_shutdown();

// Resultado determinístico para probes (substitui o Tesseract em Process).
void spectacle_qt_ocr_set_fake(bool enabled,
                               const QString &text,
                               bool success,
                               int delay_ms);
int spectacle_qt_ocr_timeout_ms();
// Override do timeout (ms) para probes; 0 volta ao valor padrão/env.
void spectacle_qt_ocr_set_timeout_override(int timeout_ms);

// Mapa QVariantMap {codigo: nome} para SpectacleCore.ocrAvailableLanguages().
QVariant spectacle_qt_ocr_language_map(const QStringList &codes, const QStringList &names);

// Notificação `ocrTextExtracted` + ação "Open in Text Editor".
void spectacle_qt_ocr_notify_text_extracted(const QString &text,
                                            const QString &notification_text);
QString spectacle_qt_ocr_write_temp_text(const QString &text, const QString &timestamp);
// Ativação da ação "Open in Text Editor" (OCR-17): grava o temp
// spectacle_ocr_<timestamp>.txt (autoRemove=false) e abre via KIO::OpenUrlJob
// com startup id da notificação e setDeleteTemporaryFile(true).
void spectacle_qt_ocr_set_fake_text_editor(bool enabled);
QString spectacle_qt_ocr_launch_text_editor(const QString &text, const QString &timestamp);
QString spectacle_qt_ocr_activate_last_text_action(const QString &timestamp_override = QString());
int spectacle_qt_ocr_text_editor_launch_count();
QString spectacle_qt_ocr_last_text_editor_url();
QString spectacle_qt_ocr_last_text_editor_text();
bool spectacle_qt_ocr_last_text_editor_delete_temp();
QString spectacle_qt_ocr_last_text_editor_startup_id();
QString spectacle_qt_ocr_last_notification_action_label();
bool spectacle_qt_ocr_last_notification_has_action();
// True quando a ação KNotificationAction real está viva (KNotification +
// sessão D-Bus); false no fallback sem barramento.
bool spectacle_qt_ocr_last_notification_action_live();
int spectacle_qt_ocr_notification_count();
QString spectacle_qt_ocr_last_notification_event();
QString spectacle_qt_ocr_last_notification_title();
QString spectacle_qt_ocr_last_notification_text();
QString spectacle_qt_ocr_last_temp_path();
