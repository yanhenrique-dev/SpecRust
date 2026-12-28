#pragma once

// Camada mecânica de bindings Qt -> Rust (estilo cxx-qt-lib): apenas fábricas
// e adaptadores de tipos de valor que o cxx não consegue mapear diretamente
// (QLocale por valor, enumerações...) e coleta de dados de QScreen. Toda a
// lógica fica em Rust (`spectacle-qt/src/{qt_ffi,screens}.rs`).

#include <QDateTime>
#include <QString>
#include <QStringList>
#include <memory>

class QLocale;

std::unique_ptr<QLocale> spectacle_qt_locale_system();
std::unique_ptr<QLocale> spectacle_qt_locale_from_name(const QString &name);
QString spectacle_qt_locale_format_datetime(const QLocale &locale,
                                            const QDateTime &dt,
                                            const QString &token);
QString spectacle_qt_locale_native_language_name(const QLocale &locale);
QString spectacle_qt_locale_language_name(const QLocale &locale);

QStringList spectacle_qt_screen_entries();
QString spectacle_qt_platform_name();
double spectacle_qt_device_pixel_ratio();
void spectacle_qt_set_desktop_file_name(const QString &name);
