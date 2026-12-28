#include "qt_ffi.h"

#include <QGuiApplication>
#include <QLocale>
#include <QScreen>

std::unique_ptr<QLocale> spectacle_qt_locale_system()
{
    return std::make_unique<QLocale>(QLocale::system());
}

std::unique_ptr<QLocale> spectacle_qt_locale_from_name(const QString &name)
{
    return std::make_unique<QLocale>(name);
}

QString spectacle_qt_locale_format_datetime(const QLocale &locale,
                                            const QDateTime &dt,
                                            const QString &token)
{
    return locale.toString(dt, token);
}

QString spectacle_qt_locale_native_language_name(const QLocale &locale)
{
    return locale.nativeLanguageName();
}

QString spectacle_qt_locale_language_name(const QLocale &locale)
{
    return QLocale::languageToString(locale.language());
}

QStringList spectacle_qt_screen_entries()
{
    QStringList entries;
    for (QScreen *screen : QGuiApplication::screens()) {
        const QRect g = screen->geometry();
        entries.append(QStringLiteral("%1\t%2\t%3\t%4\t%5\t%6")
                           .arg(screen->name())
                           .arg(g.x())
                           .arg(g.y())
                           .arg(g.width())
                           .arg(g.height())
                           .arg(QString::number(screen->devicePixelRatio(), 'g', 17)));
    }
    return entries;
}

QString spectacle_qt_platform_name()
{
    return QGuiApplication::platformName();
}

double spectacle_qt_device_pixel_ratio()
{
    return qGuiApp ? qGuiApp->devicePixelRatio() : 1.0;
}

void spectacle_qt_set_desktop_file_name(const QString &name)
{
    if (!name.isEmpty()) {
        QGuiApplication::setDesktopFileName(name);
    }
}
