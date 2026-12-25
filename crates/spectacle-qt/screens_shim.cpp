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
