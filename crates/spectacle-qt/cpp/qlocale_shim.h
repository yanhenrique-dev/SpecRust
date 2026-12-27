#pragma once

#include <QString>
#include <cstdint>

// Formata um token de data/hora usando QLocale::system() real (UTC), como o
// ExportManager C++ faz com QLocale::system().toString(QDateTime, token).
QString qt_format_date_token(std::int64_t msecs_since_epoch, const QString &token);

// Nomes localizados de idioma para o catálogo OCR (equivalente a
// QLocale(iso).nativeLanguageName() / QLocale::languageToString()).
QString qt_locale_native_language_name(const QString &iso_code);
QString qt_locale_language_name(const QString &iso_code);
