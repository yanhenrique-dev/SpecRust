#include "annotation_shim.h"

#include <QImage>
#include <QMetaEnum>
#include <QMetaObject>
#include <QObject>
#include <QPointF>
#include <QPointer>
#include <QRectF>
#include <QTimer>
#include <QVariant>
#include <memory>

#include "core_factory.h"

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
#include <kquickimageeditor/annotationdocument.h>
#include <kquickimageeditor/annotationtool.h>
#endif

namespace {
QPointer<QObject> g_document;
std::unique_ptr<QTimer> g_syncTimer;
QMetaObject::Connection g_repaintConnection;
QMetaObject::Connection g_timerConnection;
int g_syncCount = 0;
int g_repaintCount = 0;

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
AnnotationDocument *annotationDocument()
{
    return qobject_cast<AnnotationDocument *>(g_document.data());
}
#endif

bool renderDocumentToExport()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    QImage image = document->renderToImage();
    if (image.isNull()) {
        return false;
    }
    const QPointF canvasPos = document->canvasRect().topLeft();
    image.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    image.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    ++g_syncCount;
    spectacle_qt_export_manager_set_image(QVariant::fromValue(image));
    return true;
#else
    return false;
#endif
}

void ensureTimer()
{
    if (g_syncTimer) {
        return;
    }
    g_syncTimer = std::make_unique<QTimer>();
    g_syncTimer->setSingleShot(true);
    g_syncTimer->setInterval(400);
    g_timerConnection = QObject::connect(g_syncTimer.get(), &QTimer::timeout, []() {
        renderDocumentToExport();
    });
}
}

bool spectacle_qt_annotation_available()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    return true;
#else
    return false;
#endif
}

bool spectacle_qt_annotation_attach(const QVariant &documentVariant)
{
    if (g_repaintConnection) {
        QObject::disconnect(g_repaintConnection);
        g_repaintConnection = {};
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    g_document = documentVariant.value<QObject *>();
    if (!g_document) {
        return false;
    }
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    ensureTimer();
    g_repaintConnection = QObject::connect(
        document,
        &AnnotationDocument::repaintNeeded,
        g_syncTimer.get(),
        [](AnnotationDocument::RepaintTypes) {
            ++g_repaintCount;
            if (g_syncTimer) {
                g_syncTimer->start();
            }
        });
    return true;
#else
    return false;
#endif
}

bool spectacle_qt_annotation_attached()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    return annotationDocument() != nullptr;
#else
    return false;
#endif
}

QVariant spectacle_qt_annotation_document_variant()
{
    return QVariant::fromValue<QObject *>(g_document.data());
}

bool spectacle_qt_annotation_timer_active()
{
    return g_syncTimer && g_syncTimer->isActive();
}

int spectacle_qt_annotation_sync_count()
{
    return g_syncCount;
}

int spectacle_qt_annotation_repaint_count()
{
    return g_repaintCount;
}

bool spectacle_qt_annotation_sync_now()
{
    if (!g_syncTimer || !g_syncTimer->isActive()) {
        return false;
    }
    g_syncTimer->stop();
    return renderDocumentToExport();
}

bool spectacle_qt_annotation_render_to_export()
{
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    return renderDocumentToExport();
}

QVariant spectacle_qt_annotation_render_image()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return QVariant();
    }
    QImage image = document->renderToImage();
    if (image.isNull()) {
        return QVariant();
    }
    const QPointF canvasPos = document->canvasRect().topLeft();
    image.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    image.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    return QVariant::fromValue(image);
#else
    return QVariant();
#endif
}

bool spectacle_qt_annotation_new_capture_from_file(const QString &path)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    document->clearAnnotations();
    document->setBaseImage(path);
    // clearAnnotations/setBaseImage emitem repaintNeeded e reiniciam o timer;
    // setExportImage (upstream) para o timer ao final.
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    const QImage baseImage = document->baseImage();
    if (baseImage.isNull()) {
        return false;
    }
    QImage image = baseImage;
    const QPointF canvasPos = document->canvasRect().topLeft();
    image.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    image.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    ++g_syncCount;
    spectacle_qt_export_manager_set_image(QVariant::fromValue(image));
    return true;
#else
    Q_UNUSED(path);
    return false;
#endif
}

bool spectacle_qt_annotation_new_capture_from_image(const QVariant &imageVariant)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    const QImage image = imageVariant.value<QImage>();
    if (image.isNull()) {
        return false;
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    document->clearAnnotations();
    document->setBaseImage(image);
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    const QImage baseImage = document->baseImage();
    const QPointF canvasPos = document->canvasRect().topLeft();
    QImage exported = baseImage;
    exported.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    exported.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    ++g_syncCount;
    spectacle_qt_export_manager_set_image(QVariant::fromValue(exported));
    return true;
#else
    Q_UNUSED(imageVariant);
    return false;
#endif
}

bool spectacle_qt_annotation_crop_canvas(double x, double y, double width, double height)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    document->cropCanvas(QRectF(x, y, width, height));
    if (g_syncTimer && g_syncTimer->isActive()) {
        g_syncTimer->stop();
    }
    return renderDocumentToExport();
#else
    Q_UNUSED(x);
    Q_UNUSED(y);
    Q_UNUSED(width);
    Q_UNUSED(height);
    return false;
#endif
}

bool spectacle_qt_annotation_crop_canvas_locked(double x, double y, double width, double height)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    document->cropCanvas(QRectF(x, y, width, height));
    return true;
#else
    Q_UNUSED(x);
    Q_UNUSED(y);
    Q_UNUSED(width);
    Q_UNUSED(height);
    return false;
#endif
}

void spectacle_qt_annotation_detach()
{
    if (g_repaintConnection) {
        QObject::disconnect(g_repaintConnection);
        g_repaintConnection = {};
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    g_document.clear();
    g_repaintCount = 0;
}

int spectacle_qt_annotation_undo_depth()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    return document ? document->undoStackDepth() : 0;
#else
    return 0;
#endif
}

int spectacle_qt_annotation_redo_depth()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    return document ? document->redoStackDepth() : 0;
#else
    return 0;
#endif
}

int spectacle_qt_annotation_tool_type()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    return document && document->tool() ? int(document->tool()->type()) : -1;
#else
    return -1;
#endif
}

QString spectacle_qt_annotation_tool_type_name()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document || !document->tool()) {
        return QString();
    }
    const QMetaEnum metaEnum = QMetaEnum::fromType<AnnotationTool::Tool>();
    return QString::fromLatin1(metaEnum.valueToKey(int(document->tool()->type())));
#else
    return QString();
#endif
}
