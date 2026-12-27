#include "core_factory.h"
#include "capture_window.h"
#include "ocr_shim.h"

#include <QCoreApplication>
#include <cstdint>
#include <QDebug>
#include <QGuiApplication>
#include <QMetaObject>
#include <QObject>
#include <QPointer>
#include <QQmlEngine>
#include <QQuickView>
#include <QWindow>
#include <QImage>
#include <QTimer>
#include <QQmlEngine>
#include <QQuickItem>
#include <QVariant>

#include "export_shim.h"
#include "spectacle_debug.h"

namespace {
QPointer<CaptureWindow> g_mainDialog;

QObject *spectacleCoreObject()
{
    QQmlEngine *engine = spectacle_qt_shared_qml_engine();
    if (!engine) {
        return nullptr;
    }
    return engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
}
}

void spectacle_qt_main_set_desktop_file(const QString &desktop_file)
{
    if (!desktop_file.isEmpty()) {
        QGuiApplication::setDesktopFileName(desktop_file);
    }
}

void spectacle_qt_main_show_dialog()
{
    spectacle_qt_capture_activation_token();
    if (g_mainDialog) {
        g_mainDialog->show();
        g_mainDialog->raise();
        g_mainDialog->requestActivate();
        return;
    }
    auto *window = new CaptureWindow();
    if (!window->loadDialog()) {
        delete window;
        return;
    }
    g_mainDialog = window;
    window->show();
}

bool spectacle_qt_main_dialog_visible()
{
    return g_mainDialog && g_mainDialog->isVisible();
}

int spectacle_qt_main_window_count()
{
    int count = 0;
    const QList<QWindow *> windows = QGuiApplication::topLevelWindows();
    for (QWindow *window : windows) {
        if (window->isVisible()) {
            ++count;
        }
    }
    return count;
}

void spectacle_qt_main_process_events(int max_ms)
{
    QCoreApplication::processEvents(QEventLoop::AllEvents, max_ms);
}

bool spectacle_qt_main_edit_existing(const QString &path)
{
    QObject *core = spectacleCoreObject();
    if (!core) {
        return false;
    }
    bool ok = false;
    QMetaObject::invokeMethod(core, "editExistingImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, ok), Q_ARG(QString, path));
    return ok;
}

bool spectacle_qt_main_start_recording(int mode,
                                       bool with_pointer,
                                       const QString &output_url)
{
    QObject *core = spectacleCoreObject();
    if (!core) {
        return false;
    }
    return QMetaObject::invokeMethod(core, "startRecordingWithOutput", Qt::DirectConnection,
                                     Q_ARG(int, mode), Q_ARG(bool, with_pointer),
                                     Q_ARG(QString, output_url));
}

void spectacle_qt_main_finish_recording()
{
    if (QObject *core = spectacleCoreObject()) {
        QMetaObject::invokeMethod(core, "finishRecording", Qt::DirectConnection);
    }
}

void spectacle_qt_main_capture(int grab_mode,
                               std::int64_t delay_ms,
                               bool include_pointer,
                               bool include_decorations,
                               bool include_shadow,
                               int start_mode)
{
    qInfo().noquote() << "SPECTACLE_MAIN_CAPTURE"
                      << "grab_mode=" << grab_mode << "delay_ms=" << delay_ms
                      << "pointer=" << include_pointer
                      << "decorations=" << include_decorations
                      << "shadow=" << include_shadow
                      << "start_mode=" << start_mode;
}

namespace {
QObject *exportManagerObject()
{
    QQmlEngine *engine = spectacle_qt_shared_qml_engine();
    if (!engine) {
        return nullptr;
    }
    return engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ExportManager"));
}
}

void spectacle_qt_main_set_no_notify(bool no_notify)
{
    if (QObject *manager = exportManagerObject()) {
        manager->setProperty("noNotify", no_notify);
    }
}

void spectacle_qt_main_show_error_message(const QString &message, int start_mode)
{
    if (start_mode != 0) {
        spectacle_qt_core_show_error_message(message, start_mode);
        return;
    }
    qCWarning(SPECTACLE_LOG).noquote()
        << "SPECTACLE_ERROR_MESSAGE start_mode=" << start_mode << "message=" << message;
    // UIV-36: em GUI, erro de captura sem janela visível abre o viewer/diálogo
    // com mensagem inline (sem QMessageBox modal); se já há viewer visível,
    // apenas publica a mensagem inline.
    if (spectacle_qt_core_viewer_visible()) {
        spectacle_qt_inline_message_push_text(message, 2, 0);
        qCInfo(SPECTACLE_LOG).noquote()
            << "SPECTACLE_ERROR_VIEWER shown=1 inline=1 message=" << message;
        return;
    }
    bool hasVisibleWindow = false;
    const auto windows = QGuiApplication::allWindows();
    for (QWindow *window : windows) {
        if (!window || !window->isVisible()) {
            continue;
        }
        if (window->type() == Qt::Popup || window->type() == Qt::ToolTip) {
            continue;
        }
        const auto typeFlags = window->flags() & Qt::WindowType_Mask;
        if (typeFlags == Qt::Window || typeFlags == Qt::Dialog) {
            hasVisibleWindow = true;
            break;
        }
    }
    if (hasVisibleWindow) {
        spectacle_qt_core_show_error_message(message, start_mode);
        return;
    }
    spectacle_qt_main_show_dialog();
    spectacle_qt_inline_message_push_text(message, 2, 0);
    qCInfo(SPECTACLE_LOG).noquote()
        << "SPECTACLE_ERROR_VIEWER shown=1 inline=1 message=" << message;
}

void spectacle_qt_main_set_fake_recording(bool enabled)
{
    if (QObject *core = spectacleCoreObject()) {
        QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                  Q_ARG(bool, enabled));
    }
}

void spectacle_qt_main_set_capture_delay(int remaining_ms, double progress)
{
    if (QObject *core = spectacleCoreObject()) {
        core->setProperty("captureTimeRemaining", remaining_ms);
        core->setProperty("captureProgress", progress);
    }
    CaptureWindow::setTitleForAll(remaining_ms > 0 ? CaptureWindow::Timer
                                                   : CaptureWindow::Previous);
}

void spectacle_qt_main_cancel_screenshot()
{
    if (QObject *core = spectacleCoreObject()) {
        QMetaObject::invokeMethod(core, "cancelScreenshot", Qt::DirectConnection);
    }
}

int spectacle_qt_main_capture_delay_begin()
{
    return CaptureWindow::beginCaptureDelay();
}

void spectacle_qt_main_capture_delay_hide()
{
    CaptureWindow::hideCaptureDelayWindows();
}

void spectacle_qt_main_capture_delay_restore()
{
    CaptureWindow::restoreCaptureDelayWindows();
}

bool spectacle_qt_main_has_viewer_window()
{
    return CaptureWindow::hasVisibleViewerWindow();
}

void spectacle_qt_main_shutdown()
{
    // Encerra o worker OCR (Tesseract) antes dos destrutores estáticos.
    spectacle_qt_ocr_shutdown();
    if (!QGuiApplication::instance()) {
        return;
    }
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *window : windows) {
        auto *captureWindow = qobject_cast<CaptureWindow *>(window);
        if (!captureWindow) {
            continue;
        }
        captureWindow->close();
        captureWindow->deleteLater();
    }
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

bool spectacle_qt_main_show_region_overlay(const QByteArray &rgba,
                                        int width,
                                        int height,
                                        double scale,
                                        double logicalX,
                                        double logicalY,
                                        const QString &subGeometries,
                                        const QString &title)
{
    if (width <= 0 || height <= 0 || rgba.size() < width * height * 4) {
        return false;
    }
    spectacle_qt_capture_activation_token();
    QObject *core = spectacleCoreObject();
    if (!core) {
        return false;
    }
    QImage image(width, height, QImage::Format_RGBA8888);
    for (int y = 0; y < height; ++y) {
        memcpy(image.scanLine(y), rgba.constData() + y * width * 4, width * 4);
    }
    if (scale > 0.0) {
        image.setDevicePixelRatio(scale);
    }
    QList<double> flatSubGeometries;
    const QStringList entries =
        subGeometries.split(QLatin1Char(';'), Qt::SkipEmptyParts);
    for (const QString &entry : entries) {
        const QStringList parts = entry.split(QLatin1Char(','));
        if (parts.size() != 5) {
            continue;
        }
        for (const QString &part : parts) {
            bool ok = false;
            const double value = part.toDouble(&ok);
            if (ok) {
                flatSubGeometries.append(value);
            }
        }
    }
    const QVariant metadataImage = spectacle_qt_export_with_metadata(
        QVariant::fromValue(image), scale, logicalX, logicalY, flatSubGeometries, title);
    if (metadataImage.canConvert<QImage>()) {
        image = metadataImage.value<QImage>();
    }
    if (!title.isEmpty()) {
        image.setText(QStringLiteral("title"), title);
    }
    const QPointF logicalPos(image.text(QStringLiteral("logicalX")).toDouble(),
                             image.text(QStringLiteral("logicalY")).toDouble());
    const QRectF imageRect(logicalPos, image.deviceIndependentSize());
    const auto screens = QGuiApplication::screens();
    QList<QRectF> logicalScreens;
    for (QScreen *screen : screens) {
        logicalScreens.append(CaptureWindow::logicalScreenGeometry(screen));
    }
    const QList<int> indexes =
        CaptureWindow::screenIndexesForCapture(logicalScreens, imageRect, false);
    QList<CaptureWindow *> createdWindows;
    for (int index : indexes) {
        auto *candidate = new CaptureWindow(screens.at(index));
        if (!candidate->loadOverlay()) {
            delete candidate;
            continue;
        }
        createdWindows.append(candidate);
    }
    if (createdWindows.isEmpty() && screens.isEmpty()) {
        auto *candidate = new CaptureWindow();
        if (candidate->loadOverlay()) {
            createdWindows.append(candidate);
        } else {
            delete candidate;
        }
    }
    if (createdWindows.isEmpty()) {
        qCWarning(SPECTACLE_LOG).noquote() << "SPECTACLE_MAIN_REGION no overlay window created";
        return false;
    }
    bool captureOk = false;
    QMetaObject::invokeMethod(core, "setCaptureImageFromVariant", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk),
                              Q_ARG(QVariant, QVariant::fromValue(image)));
    if (!captureOk) {
        qCWarning(SPECTACLE_LOG).noquote() << "SPECTACLE_MAIN_REGION overlay capture image failed";
        for (CaptureWindow *candidate : createdWindows) {
            delete candidate;
        }
        return false;
    }
    for (CaptureWindow *candidate : createdWindows) {
        candidate->applyTitlePreset(CaptureWindow::Unsaved);
        candidate->show();
        candidate->setWindowStates(Qt::WindowFullScreen);
    }
    CaptureWindow *window = createdWindows.constFirst();
    window->requestActivate();
    const QByteArray fakeRect = qgetenv("SPECTACLE_REGION_FAKE_RECT");
    if (!fakeRect.isEmpty()) {
        const QList<QByteArray> parts = fakeRect.split(',');
        if (parts.size() == 4) {
            const double x = parts.at(0).toDouble();
            const double y = parts.at(1).toDouble();
            const double w = parts.at(2).toDouble();
            const double h = parts.at(3).toDouble();
            QTimer::singleShot(80, window, [x, y, w, h]() {
                QQmlEngine *engine = spectacle_qt_shared_qml_engine();
                QObject *editor = engine
                    ? engine->singletonInstance<QObject *>(
                          QStringLiteral("org.kde.spectacle.private"),
                          QStringLiteral("SelectionEditor"))
                    : nullptr;
                if (editor) {
                    QMetaObject::invokeMethod(editor, "setSelectionRect", Qt::DirectConnection,
                                              Q_ARG(double, x), Q_ARG(double, y),
                                              Q_ARG(double, w), Q_ARG(double, h));
                }
                spectacle_qt_selection_editor_accept(0);
            });
        }
    }
    qCInfo(SPECTACLE_LOG).noquote() << "SPECTACLE_MAIN_REGION overlay shown" << width << "x"
                                    << height << "scale=" << scale << "sub_geometries="
                                    << subGeometries << "title=" << title
                                    << "overlays=" << createdWindows.size()
                                    << "screens=" << screens.size()
                                    << "image_rect=" << imageRect
                                    << "auto_rect=" << fakeRect;
    return true;
}

bool spectacle_qt_main_present_capture(const QByteArray &rgba,
                                       int width,
                                       int height,
                                       double scale,
                                       double logicalX,
                                       double logicalY,
                                       const QString &subGeometries,
                                       const QString &screen,
                                       const QString &title,
                                       bool show_viewer,
                                       const QString &output_url,
                                       int start_mode)
{
    if (width <= 0 || height <= 0 || rgba.size() < width * height * 4) {
        return false;
    }
    QImage image(width, height, QImage::Format_RGBA8888);
    for (int y = 0; y < height; ++y) {
        memcpy(image.scanLine(y), rgba.constData() + y * width * 4, width * 4);
    }
    if (!screen.isEmpty()) {
        image.setText(QStringLiteral("screen"), screen);
    }
    QList<double> flatSubGeometries;
    const QStringList entries =
        subGeometries.split(QLatin1Char(';'), Qt::SkipEmptyParts);
    for (const QString &entry : entries) {
        const QStringList parts = entry.split(QLatin1Char(','));
        if (parts.size() != 5) {
            continue;
        }
        for (const QString &part : parts) {
            bool ok = false;
            const double value = part.toDouble(&ok);
            if (ok) {
                flatSubGeometries.append(value);
            }
        }
    }
    const QVariant metadataImage = spectacle_qt_export_with_metadata(
        QVariant::fromValue(image), scale, logicalX, logicalY, flatSubGeometries, title);
    QObject *manager = exportManagerObject();
    if (!manager) {
        return false;
    }
    manager->setProperty("startMode", start_mode);
    QMetaObject::invokeMethod(manager, "setImage", Qt::DirectConnection,
                              Q_ARG(QVariant, metadataImage));
    QMetaObject::invokeMethod(manager, "updateTimestamp", Qt::DirectConnection);
    if (show_viewer) {
        spectacle_qt_capture_activation_token();
        spectacle_qt_core_show_viewer();
        qInfo().noquote() << "SPECTACLE_MAIN_CAPTURE applied" << width << "x" << height
                          << "scale=" << scale << "logical=" << logicalX << logicalY
                          << "sub_geometries=" << subGeometries << "screen=" << screen
                          << "show_viewer=true" << title;
        return true;
    }
    int actions = 0;
    QMetaObject::invokeMethod(manager, "autoExportActions", Qt::DirectConnection,
                              Q_RETURN_ARG(int, actions),
                              Q_ARG(bool, false), Q_ARG(bool, false),
                              Q_ARG(bool, !output_url.isEmpty()), Q_ARG(bool, false));
    bool exported = false;
    QMetaObject::invokeMethod(manager, "exportImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, exported),
                              Q_ARG(int, actions), Q_ARG(QString, output_url));
    qInfo().noquote() << "SPECTACLE_MAIN_CAPTURE applied" << width << "x" << height
                      << "scale=" << scale << "logical=" << logicalX << logicalY
                      << "sub_geometries=" << subGeometries << "screen=" << screen
                      << "show_viewer=false actions=" << actions
                      << "exported=" << exported << "url=" << output_url;
    return exported;
}
