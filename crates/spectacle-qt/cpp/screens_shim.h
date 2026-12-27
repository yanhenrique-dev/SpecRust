#pragma once

#include <QRectF>
#include <QStringList>

// União das telas para o singleton QML Geometry:
// logical=true -> Geometry::logicalScreensRect(), false -> platformUnifiedRect().
QRectF spectacle_qt_screens_rect(bool logical);
// CAP-13/32: telas do QGuiApplication para composição/metadados do backend.
// Cada linha: name\tx\ty\tw\th\tdpr (geometria de QScreen::geometry).
QStringList spectacle_qt_screen_entries();
bool spectacle_qt_platform_is_wayland();
double spectacle_qt_device_pixel_ratio();
