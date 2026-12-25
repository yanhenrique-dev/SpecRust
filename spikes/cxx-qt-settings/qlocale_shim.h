#pragma once

#include <QString>
#include <cstdint>

// Formata um token de data/hora usando QLocale::system() real (UTC), como o
// ExportManager C++ faz com QLocale::system().toString(QDateTime, token).
QString qt_format_date_token(std::int64_t msecs_since_epoch, const QString &token);
