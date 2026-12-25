#include "qlocale_shim.h"

#include <QDateTime>
#include <QLocale>
#include <QTimeZone>

QString qt_format_date_token(std::int64_t msecs_since_epoch, const QString &token)
{
    const QDateTime dt = QDateTime::fromMSecsSinceEpoch(msecs_since_epoch, QTimeZone::UTC);
    return QLocale::system().toString(dt, token);
}
