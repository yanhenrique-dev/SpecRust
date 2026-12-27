#include "qlocale_shim.h"

#include <QDateTime>
#include <QLocale>
#include <QTimeZone>

QString qt_format_date_token(std::int64_t msecs_since_epoch, const QString &token)
{
    const QDateTime dt = QDateTime::fromMSecsSinceEpoch(msecs_since_epoch, QTimeZone::UTC);
    return QLocale::system().toString(dt, token);
}

QString qt_locale_native_language_name(const QString &iso_code)
{
    return QLocale(iso_code).nativeLanguageName();
}

QString qt_locale_language_name(const QString &iso_code)
{
    return QLocale::languageToString(QLocale(iso_code).language());
}
