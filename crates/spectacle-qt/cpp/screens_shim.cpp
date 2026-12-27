#include "screens_shim.h"

#include <QGuiApplication>
#include <QScreen>

namespace {
bool platformIsWayland()
{
    return QGuiApplication::platformName().contains(QStringLiteral("wayland"));
}
}

QRectF spectacle_qt_screens_rect(bool logical)
{
    QRectF rect;
    const qreal dpr = qGuiApp->devicePixelRatio();
    for (QScreen *screen : QGuiApplication::screens()) {
        QRectF r = QRectF(screen->geometry());
        if (logical && !r.isEmpty() && !platformIsWayland()) {
            r = QRectF(r.x() / dpr, r.y() / dpr, r.width(), r.height());
        }
        rect |= r;
    }
    return rect;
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

bool spectacle_qt_platform_is_wayland()
{
    return platformIsWayland();
}

double spectacle_qt_device_pixel_ratio()
{
    return qGuiApp ? qGuiApp->devicePixelRatio() : 1.0;
}
