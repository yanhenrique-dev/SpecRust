#include "core_factory.h"
#include "capture_window.h"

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

bool spectacle_qt_main_start_recording(int mode, bool with_pointer)
{
    QObject *core = spectacleCoreObject();
    if (!core) {
        return false;
    }
    return QMetaObject::invokeMethod(core, "startRecording", Qt::DirectConnection,
                                     Q_ARG(int, mode), Q_ARG(bool, with_pointer));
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
    if (QObject *core = spectacleCoreObject()) {
        QMetaObject::invokeMethod(core, "takeNewScreenshot", Qt::DirectConnection);
    }
}
