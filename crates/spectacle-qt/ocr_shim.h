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
int spectacle_qt_ocr_notification_count();
QString spectacle_qt_ocr_last_notification_event();
QString spectacle_qt_ocr_last_notification_title();
QString spectacle_qt_ocr_last_notification_text();
QString spectacle_qt_ocr_last_temp_path();
