#pragma once

#include <QRectF>

// União das telas para o singleton QML Geometry:
// logical=true -> Geometry::logicalScreensRect(), false -> platformUnifiedRect().
QRectF spectacle_qt_screens_rect(bool logical);
