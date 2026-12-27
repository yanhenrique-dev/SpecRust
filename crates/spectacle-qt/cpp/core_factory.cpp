#include "core_factory.h"

#include <cmath>
#include <QDir>
#include <QMessageBox>
#include <QGuiApplication>
#include <QScreen>
#include <QTimer>
#include <QList>
#include <QMetaObject>
#include <QObject>
#include <QPointer>
#include <QVariantMap>
#include <QSessionManager>
#include <QWindow>
#include <QQmlEngine>

#include "capture_window.h"
#include "spectacle_debug.h"
#include "export_shim.h"
#include "spectacle-qt/src/core.cxxqt.h"

#ifdef SPECTACLE_QT_KF6_I18N
#include <KLocalizedString>
#include <QCoreApplication>
#include <QEvent>
#include <QLocale>
#include <QIcon>
#include <QSet>
#include <QStandardPaths>
#endif

namespace {
QList<QPointer<QObject>> g_captureModeModels;
QList<QPointer<QObject>> g_recordingModeModels;
QList<QPointer<QObject>> g_videoFormatModels;
QPointer<QObject> g_inlineMessageModel;
QPointer<QObject> g_exportManager;
QPointer<QObject> g_spectacleCore;
QPointer<QObject> g_settings;
QPointer<QObject> g_selectionEditor;
QPointer<CaptureWindow> g_ocrViewerWindow;
QList<QPointer<CaptureWindow>> g_recordingOverlays;

void registerModel(QList<QPointer<QObject>> &registry, std::size_t address)
{
    auto *object = reinterpret_cast<QObject *>(address);
    if (!object) {
        return;
    }
    registry.removeAll(QPointer<QObject>());
    if (!registry.contains(QPointer<QObject>(object))) {
        registry.append(QPointer<QObject>(object));
    }
}

void broadcastModes(QList<QPointer<QObject>> &registry, const char *method, int modes)
{
    for (int i = registry.size() - 1; i >= 0; --i) {
        QObject *object = registry.at(i).data();
        if (!object) {
            registry.removeAt(i);
            continue;
        }
        QMetaObject::invokeMethod(object, method, Qt::DirectConnection, Q_ARG(int, modes));
    }
}
}

std::size_t spectacle_qt_create_video_platform_object()
{
    return reinterpret_cast<std::size_t>(new spectacle_qt::VideoPlatform());
}

void spectacle_qt_destroy_video_platform_object(std::size_t video_platform)
{
    delete reinterpret_cast<spectacle_qt::VideoPlatform *>(video_platform);
}

void spectacle_qt_register_capture_mode_model(std::size_t model)
{
    registerModel(g_captureModeModels, model);
}

void spectacle_qt_register_recording_mode_model(std::size_t model)
{
    registerModel(g_recordingModeModels, model);
}

void spectacle_qt_register_video_format_model(std::size_t model)
{
    registerModel(g_videoFormatModels, model);
}

void spectacle_qt_broadcast_capture_modes(int modes)
{
    broadcastModes(g_captureModeModels, "setGrabModes", modes);
}

void spectacle_qt_main_apply_platform_modes(int grab_modes, int shutter_modes)
{
    if (QQmlEngine *engine = spectacle_qt_shared_qml_engine()) {
        if (QObject *platform = engine->singletonInstance<QObject *>(
                QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ImagePlatform"))) {
            QMetaObject::invokeMethod(platform, "setFakeModes", Qt::DirectConnection,
                                      Q_ARG(int, grab_modes), Q_ARG(int, shutter_modes));
        }
    }
    broadcastModes(g_captureModeModels, "setGrabModes", grab_modes);
}

void spectacle_qt_broadcast_recording_modes(int modes)
{
    broadcastModes(g_recordingModeModels, "setRecordingModes", modes);
}

void spectacle_qt_broadcast_video_formats(int formats)
{
    broadcastModes(g_videoFormatModels, "setFormats", formats);
}

void spectacle_qt_register_inline_message_model(std::size_t model)
{
    auto *object = reinterpret_cast<QObject *>(model);
    if (object) {
        g_inlineMessageModel = object;
    }
}

void spectacle_qt_inline_message_push(const QString &text,
                                      const QVariant &data,
                                      int type,
                                      int subtype,
                                      int controls,
                                      int behaviors)
{
    QObject *object = g_inlineMessageModel.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "pushMessage",
                              Qt::DirectConnection,
                              Q_ARG(QString, text),
                              Q_ARG(QVariant, data),
                              Q_ARG(int, type),
                              Q_ARG(int, subtype),
                              Q_ARG(int, controls),
                              Q_ARG(int, behaviors));
}

void spectacle_qt_register_spectacle_core(std::size_t core)
{
    auto *object = reinterpret_cast<QObject *>(core);
    if (object) {
        g_spectacleCore = object;
    }
}

void spectacle_qt_core_update_recorded_time(std::int64_t ms, const QString &text)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "setRecordedTimeMs",
                              Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(ms)),
                              Q_ARG(QString, text));
}

void spectacle_qt_core_set_recording_video(const QString &path)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "setRecordingVideoUrl",
                              Qt::DirectConnection,
                              Q_ARG(QString, path));
}

QString spectacle_qt_export_manager_export_recording(const QString &inputUrl,
                                                      const QString &modeLabel)
{
    QObject *object = g_exportManager.data();
    if (!object) {
        // Em --dbus/--background o singleton QML ExportManager pode ainda não
        // ter sido instanciado; resolve sob demanda para exportar a gravação.
        if (QQmlEngine *engine = spectacle_qt_shared_qml_engine()) {
            object = engine->singletonInstance<QObject *>(
                QStringLiteral("org.kde.spectacle.private"),
                QStringLiteral("ExportManager"));
            if (object) {
                g_exportManager = object;
            }
        }
    }
    if (!object) {
        return QString();
    }
    QString exported;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "exportRecordedVideo",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(QString, exported),
                                                   Q_ARG(QString, inputUrl),
                                                   Q_ARG(QString, modeLabel));
    return invoked ? exported : QString();
}

void spectacle_qt_inline_message_push_text(const QString &text, int type, int subtype)
{
    QObject *object = g_inlineMessageModel.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "pushMessage",
                              Qt::DirectConnection,
                              Q_ARG(QString, text),
                              Q_ARG(QVariant, QVariant()),
                              Q_ARG(int, type),
                              Q_ARG(int, subtype),
                              Q_ARG(int, 0),
                              Q_ARG(int, 0));
}

void spectacle_qt_inline_message_clear()
{
    QObject *object = g_inlineMessageModel.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object, "clear", Qt::DirectConnection);
}

void spectacle_qt_register_export_manager(std::size_t manager)
{
    auto *object = reinterpret_cast<QObject *>(manager);
    if (object) {
        g_exportManager = object;
    }
}

bool spectacle_qt_export_manager_invoke_print()
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "printImage",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result));
    return invoked && result;
}

bool spectacle_qt_export_manager_invoke_open_with(int index)
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "openInApplication",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result),
                                                   Q_ARG(int, index));
    return invoked && result;
}

bool spectacle_qt_export_manager_invoke_open_with_dialog()
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "openWithDialog",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result));
    return invoked && result;
}

bool spectacle_qt_export_manager_invoke_share()
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "shareImage",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result));
    return invoked && result;
}

void spectacle_qt_export_manager_set_image(const QVariant &image)
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "setImage",
                              Qt::DirectConnection,
                              Q_ARG(QVariant, image));
}

QVariant spectacle_qt_export_manager_current_image()
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return QVariant();
    }
    QVariant image;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "currentImage",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(QVariant, image));
    return invoked ? image : QVariant();
}

bool spectacle_qt_export_manager_image_valid()
{
    const QVariant image = spectacle_qt_export_manager_current_image();
    return !spectacle_qt_export_image_is_null(image);
}

void spectacle_qt_export_manager_update_timestamp()
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object, "updateTimestamp", Qt::DirectConnection);
}

void spectacle_qt_inline_message_push_spec(const QString &text,
                                           int type,
                                           int subtype,
                                           int controls,
                                           int behaviors)
{
    QObject *object = g_inlineMessageModel.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "pushMessage",
                              Qt::DirectConnection,
                              Q_ARG(QString, text),
                              Q_ARG(QVariant, QVariant()),
                              Q_ARG(int, type),
                              Q_ARG(int, subtype),
                              Q_ARG(int, controls),
                              Q_ARG(int, behaviors));
}

void spectacle_qt_core_ocr_init_finished(bool success,
                                         const QStringList &available,
                                         const QStringList &active)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "ocrInitFinished",
                              Qt::DirectConnection,
                              Q_ARG(bool, success),
                              Q_ARG(QStringList, available),
                              Q_ARG(QStringList, active));
}

void spectacle_qt_core_ocr_languages_changed(const QStringList &active, bool success)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "ocrLanguagesChanged",
                              Qt::DirectConnection,
                              Q_ARG(QStringList, active),
                              Q_ARG(bool, success));
}

void spectacle_qt_core_ocr_image_processed(const QString &text,
                                           const QStringList &active,
                                           bool success)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "ocrImageProcessed",
                              Qt::DirectConnection,
                              Q_ARG(QString, text),
                              Q_ARG(QStringList, active),
                              Q_ARG(bool, success));
}

void spectacle_qt_core_ocr_timeout()
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object, "ocrTimeout", Qt::DirectConnection);
}

namespace {
QVariantMap coreOcrLanguageMap()
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return {};
    }
    QVariant mapVariant;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "ocrAvailableLanguages",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(QVariant, mapVariant));
    return (invoked && mapVariant.canConvert<QVariantMap>()) ? mapVariant.toMap()
                                                            : QVariantMap();
}
}

bool spectacle_qt_core_ocr_available()
{
    QObject *object = g_spectacleCore.data();
    return object && object->property("ocrAvailable").toBool();
}

int spectacle_qt_core_ocr_status()
{
    QObject *object = g_spectacleCore.data();
    return object ? object->property("ocrStatus").toInt() : 0;
}

QStringList spectacle_qt_core_ocr_language_codes()
{
    return coreOcrLanguageMap().keys();
}

QStringList spectacle_qt_core_ocr_language_names()
{
    const QVariantMap map = coreOcrLanguageMap();
    QStringList names;
    for (auto it = map.cbegin(); it != map.cend(); ++it) {
        names.append(it.value().toString());
    }
    return names;
}

bool spectacle_qt_core_start_ocr_with_language(const QString &languageCode)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "startOcrExtractionWithLanguage",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result),
                                                   Q_ARG(QString, languageCode));
    return invoked && result;
}

void spectacle_qt_core_clipboard_set_text(const QString &text)
{
    spectacle_qt_export_clipboard_set_text(text);
}

void spectacle_qt_core_hold_event_loop()
{
    spectacle_qt_export_hold_event_loop();
}

void spectacle_qt_core_release_event_loop()
{
    spectacle_qt_export_release_event_loop();
}

void spectacle_qt_core_schedule_call(std::size_t owner, int delay_ms, const QString &method)
{
    spectacle_qt_export_schedule_call(owner, delay_ms, method);
}

void spectacle_qt_register_settings(std::size_t settings)
{
    auto *object = reinterpret_cast<QObject *>(settings);
    if (object) {
        g_settings = object;
    }
}

void spectacle_qt_settings_sync_ocr(bool close_after_ocr, const QStringList &languages)
{
    QObject *object = g_settings.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "writeCloseAfterOcr",
                              Qt::DirectConnection,
                              Q_ARG(bool, close_after_ocr));
    QMetaObject::invokeMethod(object,
                              "writeOcrLanguages",
                              Qt::DirectConnection,
                              Q_ARG(QStringList, languages));
}

bool spectacle_qt_settings_sync_bool(const QString &name, bool value)
{
    QObject *object = g_settings.data();
    if (!object) {
        return false;
    }
    const QByteArray key = name.toUtf8();
    if (object->property(key.constData()).toBool() == value) {
        return true;
    }
    return object->setProperty(key.constData(), value);
}

bool spectacle_qt_settings_sync_double(const QString &name, double value)
{
    QObject *object = g_settings.data();
    if (!object) {
        return false;
    }
    const QByteArray key = name.toUtf8();
    const double current = object->property(key.constData()).toDouble();
    if (std::abs(current - value) < 0.0001) {
        return true;
    }
    return object->setProperty(key.constData(), value);
}

bool spectacle_qt_settings_sync_int(const QString &name, int value)
{
    QObject *object = g_settings.data();
    if (!object) {
        return false;
    }
    const QByteArray key = name.toUtf8();
    if (object->property(key.constData()).toInt() == value) {
        return true;
    }
    return object->setProperty(key.constData(), value);
}

void spectacle_qt_register_selection_editor(std::size_t editor)
{
    auto *object = reinterpret_cast<QObject *>(editor);
    if (object) {
        g_selectionEditor = object;
    }
}

bool spectacle_qt_selection_editor_accept(int actions)
{
    QObject *object = g_selectionEditor.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "acceptSelection",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result),
                                                   Q_ARG(int, actions));
    return invoked && result;
}

int spectacle_qt_capture_windows_count()
{
    return int(CaptureWindow::instances().size());
}

void spectacle_qt_core_handle_selection_accepted(double x,
                                                 double y,
                                                 double width,
                                                 double height,
                                                 int actions)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "handleSelectionAccepted",
                              Qt::DirectConnection,
                              Q_ARG(double, x),
                              Q_ARG(double, y),
                              Q_ARG(double, width),
                              Q_ARG(double, height),
                              Q_ARG(int, actions));
}

void spectacle_qt_core_show_viewer()
{
    spectacle_qt_capture_activation_token();
    if (g_ocrViewerWindow) {
        g_ocrViewerWindow->show();
        g_ocrViewerWindow->raise();
        return;
    }
    auto *window = new CaptureWindow();
    if (window->loadViewerExisting()) {
        g_ocrViewerWindow = window;
        window->applyTitlePreset(CaptureWindow::Unsaved);
        window->show();
    } else {
        delete window;
    }
}

bool spectacle_qt_core_viewer_visible()
{
    return g_ocrViewerWindow && g_ocrViewerWindow->isVisible();
}

QString spectacle_qt_core_viewer_title()
{
    return g_ocrViewerWindow ? g_ocrViewerWindow->title() : QString();
}

void spectacle_qt_core_set_viewer_title(int preset, const QString &fileName)
{
    if (!g_ocrViewerWindow) {
        return;
    }
    g_ocrViewerWindow->applyTitlePreset(static_cast<CaptureWindow::TitlePreset>(preset),
                                        fileName);
}

void spectacle_qt_core_set_viewer_annotating(bool annotating)
{
    if (g_ocrViewerWindow) {
        g_ocrViewerWindow->setAnnotating(annotating);
    }
}

bool spectacle_qt_core_viewer_annotating()
{
    return g_ocrViewerWindow && g_ocrViewerWindow->isAnnotating();
}

int spectacle_qt_core_visible_capture_windows()
{
    int count = 0;
    const QList<QWindow *> windows = QGuiApplication::allWindows();
    for (QWindow *window : windows) {
        if (auto *captureWindow = qobject_cast<CaptureWindow *>(window);
            captureWindow && captureWindow->isVisible()) {
            ++count;
        }
    }
    return count;
}

void spectacle_qt_core_close_capture_windows()
{
    spectacle_qt_export_close_all_windows();
    if (g_ocrViewerWindow) {
        g_ocrViewerWindow->close();
    }
}

void spectacle_qt_core_show_recording_overlays()
{
    if (!QGuiApplication::instance()) {
        return;
    }
    CaptureWindow *acceptWindow = nullptr;
    const auto screens = QGuiApplication::screens();
    QList<QRectF> logicalScreens;
    for (QScreen *screen : screens) {
        logicalScreens.append(CaptureWindow::logicalScreenGeometry(screen));
    }
    const QList<int> indexes = CaptureWindow::screenIndexesForCapture(logicalScreens, QRectF(), true);
    for (int index : indexes) {
        QScreen *screen = screens.at(index);
        auto *window = new CaptureWindow(screen);
        if (!window->loadOverlay()) {
            delete window;
            continue;
        }
        window->show();
        g_recordingOverlays.append(window);
        if (!acceptWindow) {
            acceptWindow = window;
        }
    }
    if (!acceptWindow && screens.isEmpty()) {
        auto *window = new CaptureWindow();
        if (window->loadOverlay()) {
            window->show();
            g_recordingOverlays.append(window);
            acceptWindow = window;
        } else {
            delete window;
        }
    }
    CaptureWindow::setTitleForAll(CaptureWindow::Unsaved);
    qInfo().noquote() << "RECORDING_EVENT region overlay shown windows="
                      << spectacle_qt_capture_windows_count() << "screens=" << screens.size();
    const QByteArray fakeRect = qgetenv("SPECTACLE_REGION_FAKE_RECT");
    if (acceptWindow && !fakeRect.isEmpty()) {
        const QList<QByteArray> parts = fakeRect.split(',');
        if (parts.size() == 4) {
            const double x = parts.at(0).toDouble();
            const double y = parts.at(1).toDouble();
            const double w = parts.at(2).toDouble();
            const double h = parts.at(3).toDouble();
            QPointer<CaptureWindow> guard(acceptWindow);
            QTimer::singleShot(80, acceptWindow, [guard, x, y, w, h]() {
                if (!guard) {
                    return;
                }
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
}

void spectacle_qt_core_begin_recording_region()
{
    if (!g_spectacleCore) {
        return;
    }
    QMetaObject::invokeMethod(g_spectacleCore.data(),
                              "beginRecordingRegion",
                              Qt::DirectConnection);
}

void spectacle_qt_core_prepare_recording_overlays()
{
    const int count = CaptureWindow::prepareRecordingOverlays();
    qInfo().noquote() << "RECORDING_EVENT region overlay prepared windows=" << count;
}

void spectacle_qt_core_close_recording_overlays()
{
    const auto windows = g_recordingOverlays;
    g_recordingOverlays.clear();
    int closed = 0;
    for (const QPointer<CaptureWindow> &window : windows) {
        if (window) {
            window->close();
            window->deleteLater();
            ++closed;
        }
    }
    if (closed > 0) {
        qInfo().noquote() << "RECORDING_EVENT region overlay closed windows=" << closed;
    }
}

// Mesmo caminho de `spectacle-qt/src/config.rs::config_path`
// (`SPECTACLE_CONFIG` ou `$XDG_CONFIG_HOME/spectaclerc` / `$HOME/.config/spectaclerc`).
QString spectacle_qt_config_path()
{
    const QByteArray overridePath = qgetenv("SPECTACLE_CONFIG");
    if (!overridePath.isEmpty()) {
        return QString::fromLocal8Bit(overridePath);
    }
    const QByteArray configHome = qgetenv("XDG_CONFIG_HOME");
    if (!configHome.isEmpty()) {
        return QDir(QString::fromLocal8Bit(configHome)).filePath(QStringLiteral("spectaclerc"));
    }
    const QByteArray home = qgetenv("HOME");
    if (!home.isEmpty()) {
        return QDir(QString::fromLocal8Bit(home) + QStringLiteral("/.config"))
            .filePath(QStringLiteral("spectaclerc"));
    }
    return QDir::current().filePath(QStringLiteral("spectaclerc"));
}

int spectacle_qt_export_manager_auto_export_actions()
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return 0;
    }
    int actions = 0;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "autoExportActions",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(int, actions),
                                                   Q_ARG(bool, false),
                                                   Q_ARG(bool, false),
                                                   Q_ARG(bool, false),
                                                   Q_ARG(bool, false));
    return invoked ? actions : 0;
}

bool spectacle_qt_export_manager_export_actions(int actions, const QString &url)
{
    QObject *object = g_exportManager.data();
    if (!object) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "exportImage",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, result),
                                                   Q_ARG(int, actions),
                                                   Q_ARG(QString, url));
    return invoked && result;
}

void spectacle_qt_core_set_ocr_config_sync_suspended(bool suspended)
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return;
    }
    QMetaObject::invokeMethod(object,
                              "ocrSetConfigSyncSuspended",
                              Qt::DirectConnection,
                              Q_ARG(bool, suspended));
}

bool spectacle_qt_core_ocr_config_sync_suspended()
{
    QObject *object = g_spectacleCore.data();
    if (!object) {
        return false;
    }
    bool suspended = false;
    const bool invoked = QMetaObject::invokeMethod(object,
                                                   "ocrConfigSyncSuspended",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, suspended));
    return invoked && suspended;
}


void spectacle_qt_core_take_new_screenshot()
{
    if (!g_spectacleCore) {
        return;
    }
    QMetaObject::invokeMethod(g_spectacleCore.data(), "takeNewScreenshot", Qt::DirectConnection);
}

void spectacle_qt_core_set_fake_recording(bool enabled)
{
    if (!g_spectacleCore) {
        return;
    }
    const bool invoked = QMetaObject::invokeMethod(g_spectacleCore.data(),
                                                   "setFakeRecording",
                                                   Qt::DirectConnection,
                                                   Q_ARG(bool, enabled));
    qInfo().noquote() << "SPECTACLE_FAKE_RECORDING enabled=" << enabled
                      << "invoked=" << invoked;
}

void spectacle_qt_core_finish_recording()
{
    if (!g_spectacleCore) {
        return;
    }
    QMetaObject::invokeMethod(g_spectacleCore.data(), "finishRecording",
                              Qt::DirectConnection);
}

void spectacle_qt_core_start_recording_mode(int mode)
{
    if (!g_spectacleCore) {
        return;
    }
    const bool include_pointer =
        g_settings ? g_settings->property("videoIncludePointer").toBool() : false;
    const bool invoked = QMetaObject::invokeMethod(g_spectacleCore.data(),
                                                   "startRecording",
                                                   Qt::DirectConnection,
                                                   Q_ARG(int, mode),
                                                   Q_ARG(bool, include_pointer));
    if (invoked) {
        QMetaObject::invokeMethod(g_spectacleCore.data(), "recordingTick",
                                  Qt::DirectConnection);
    }
    qInfo().noquote() << "SPECTACLE_RECORDING_MENU_START mode=" << mode
                      << "pointer=" << include_pointer << "invoked=" << invoked
                      << "state=" << spectacle_qt_core_recording_state();
}

int spectacle_qt_core_recording_state()
{
    auto *core = qobject_cast<spectacle_qt::SpectacleCore *>(g_spectacleCore.data());
    if (!core) {
        return -1;
    }
    auto *videoPlatform = core->getVideoPlatform();
    return videoPlatform ? videoPlatform->getRecordingState() : -1;
}

int spectacle_qt_export_manager_start_mode()
{
    return g_exportManager ? g_exportManager->property("startMode").toInt() : 0;
}

void spectacle_qt_core_show_error_message(const QString &message, int start_mode)
{
    qCWarning(SPECTACLE_LOG).noquote()
        << "SPECTACLE_ERROR_MESSAGE start_mode=" << start_mode << "message=" << message;
    if (start_mode != 0 && start_mode != 2) {
        return; // Background: aviso apenas no stderr (MNU-24).
    }
    auto *box = new QMessageBox(QMessageBox::Critical,
                                QStringLiteral("Spectacle"),
                                message,
                                QMessageBox::Ok,
                                nullptr);
    box->setObjectName(QStringLiteral("spectacleErrorMessageDialog"));
    box->setAttribute(Qt::WA_DeleteOnClose);
    QWindow *anchor = QGuiApplication::focusWindow();
    if (!anchor) {
        const auto windows = QGuiApplication::topLevelWindows();
        for (QWindow *window : windows) {
            if (!window || !window->isVisible()) {
                continue;
            }
            if (window->type() == Qt::Popup || window->type() == Qt::ToolTip) {
                continue;
            }
            anchor = window;
            break;
        }
    }
    const bool topmost = anchor
        && (anchor->visibility() == QWindow::FullScreen
            || anchor->flags().testFlag(Qt::WindowStaysOnTopHint));
    if (topmost) {
        box->setWindowFlag(Qt::WindowStaysOnTopHint, true);
    }
    box->winId();
    if (anchor && box->windowHandle()) {
        box->windowHandle()->setTransientParent(anchor);
    }
    box->show();
    if (box->windowHandle()) {
        box->windowHandle()->requestActivate();
    }
    qCInfo(SPECTACLE_LOG).noquote()
        << "SPECTACLE_ERROR_DIALOG shown=1 start_mode=" << start_mode;
}


namespace {
void ensureI18nLocaleDirs()
{
#ifdef SPECTACLE_QT_KF6_I18N
    static const bool configured = [] {
        const QByteArray env = qgetenv("SPECTACLE_LOCALE_DIR");
        if (!env.isEmpty()) {
            const QList<QByteArray> dirs = env.split(':');
            for (const QByteArray &dir : dirs) {
                if (!dir.isEmpty()) {
                    KLocalizedString::addDomainLocaleDir(QByteArrayLiteral("spectacle"),
                                                         QString::fromLocal8Bit(dir));
                }
            }
        }
        const QString appLocale = QCoreApplication::applicationDirPath()
            + QStringLiteral("/../share/locale");
        if (QDir(appLocale).exists()) {
            KLocalizedString::addDomainLocaleDir(QByteArrayLiteral("spectacle"), appLocale);
        }
        return true;
    }();
    Q_UNUSED(configured);
#endif
}
#ifdef SPECTACLE_QT_KF6_I18N
QString keepPlaceholders(KLocalizedString message, const QString &source)
{
    // KI18n substitui %1..%n por (I18N_ARGUMENT_MISSING) sem args e marca
    // excesso se sobrarem args; nossos templates (C++/Rust) formatam os
    // placeholders depois com QString::arg/replace, então passamos de volta
    // apenas os %n presentes no msgid, preservando-os literalmente.
    int maxPlaceholder = 0;
    for (int i = 1; i <= 9; ++i) {
        if (source.contains(QStringLiteral("%%1").arg(i))) {
            maxPlaceholder = i;
        }
    }
    for (int i = 1; i <= maxPlaceholder; ++i) {
        message = message.subs(QStringLiteral("%%1").arg(i));
    }
    return message.toString();
}
#endif
} // namespace

void spectacle_qt_i18n_add_locale_dir(const QString &path)
{
#ifdef SPECTACLE_QT_KF6_I18N
    if (!path.isEmpty()) {
        KLocalizedString::addDomainLocaleDir(QByteArrayLiteral("spectacle"), path);
    }
#else
    Q_UNUSED(path);
#endif
}

QString spectacle_qt_i18n_text(const QString &context, const QString &text)
{
    ensureI18nLocaleDirs();
#ifdef SPECTACLE_QT_KF6_I18N
    const QByteArray src = text.toUtf8();
    if (src.isEmpty()) {
        return text;
    }
    if (context.isEmpty()) {
        return keepPlaceholders(ki18nd("spectacle", src.constData()), text);
    }
    const QByteArray ctx = context.toUtf8();
    return keepPlaceholders(ki18ndc("spectacle", ctx.constData(), src.constData()), text);
#else
    Q_UNUSED(context);
    return text;
#endif
}

QString spectacle_qt_i18n_text_plural(const QString &context,
                                       const QString &singular,
                                       const QString &plural,
                                       int n)
{
    ensureI18nLocaleDirs();
#ifdef SPECTACLE_QT_KF6_I18N
    const QByteArray s = singular.toUtf8();
    const QByteArray p = plural.toUtf8();
    if (context.isEmpty()) {
        return ki18ndp("spectacle", s.constData(), p.constData()).subs(n).toString();
    }
    const QByteArray ctx = context.toUtf8();
    return ki18ndcp("spectacle", ctx.constData(), s.constData(), p.constData())
        .subs(n)
        .toString();
#else
    Q_UNUSED(context);
    return (n == 1 ? singular : plural)
        .replace(QStringLiteral("%1"), QString::number(n));
#endif
}

QString spectacle_qt_i18n_text_any(const QString &text)
{
    ensureI18nLocaleDirs();
#ifdef SPECTACLE_QT_KF6_I18N
    const QByteArray src = text.toUtf8();
    QString result = keepPlaceholders(ki18nd("spectacle", src.constData()), text);
    if (result != text) {
        return result;
    }
    static const char *const contexts[] = {
        "@info",
        "@info:shell",
        "@info:notification title",
        "@info:notification",
        "@info:tooltip",
        "@action:button",
        "@action",
        "%1 is an error message",
        "%1 is the filename",
        "%1 is the filename, %2 the path to the save location",
        "recording notification title",
        "recording notification message",
        "recording notification message without shortcut",
        "@info:tooltip title for recording tray icon",
        "@info:tooltip title for rendering tray icon",
        "@info:tooltip subtitle for recording tray icon",
    };
    for (const char *context : contexts) {
        const QString candidate =
            keepPlaceholders(ki18ndc("spectacle", context, src.constData()), text);
        if (candidate != text) {
            return candidate;
        }
    }
    return text;
#else
    return text;
#endif
}

QStringList spectacle_qt_i18n_available_languages()
{
    ensureI18nLocaleDirs();
#ifdef SPECTACLE_QT_KF6_I18N
    const QSet<QString> available =
        KLocalizedString::availableDomainTranslations("spectacle");
    QStringList languages;
    for (const QString &language : available) {
        languages.append(language);
    }
    languages.sort();
    return languages;
#else
    return {};
#endif
}

void spectacle_qt_i18n_apply_language(const QString &language)
{
#ifdef SPECTACLE_QT_KF6_I18N
    ensureI18nLocaleDirs();
    const QLocale locale(language);
    QLocale::setDefault(locale);
    KLocalizedString::clearLanguages();
    if (!language.isEmpty()) {
        KLocalizedString::setLanguages(QStringList{language});
    }
    if (QCoreApplication::instance()) {
        QEvent event(QEvent::LanguageChange);
        QCoreApplication::sendEvent(QCoreApplication::instance(), &event);
    }
#else
    Q_UNUSED(language);
#endif
}


void spectacle_qt_ensure_icon_theme()
{
    QIcon::setFallbackThemeName(QStringLiteral("breeze"));
    QStringList paths = QIcon::themeSearchPaths();
    const QString genericIcons = QStandardPaths::writableLocation(
                                     QStandardPaths::GenericDataLocation)
        + QStringLiteral("/icons");
    const QStringList extra = {
        QStringLiteral("/usr/share/icons"),
        QStringLiteral("/usr/local/share/icons"),
        genericIcons,
    };
    for (const QString &path : extra) {
        if (!path.isEmpty() && !paths.contains(path)) {
            paths.append(path);
        }
    }
    QIcon::setThemeSearchPaths(paths);
    if (QIcon::themeName().isEmpty()) {
        QIcon::setThemeName(QStringLiteral("breeze"));
    }
}


bool spectacle_qt_main_keepalive_active()
{
    return spectacle_qt_export_event_loop_held();
}


namespace {
bool g_sessionManagementConnected = false;
}

bool spectacle_qt_install_session_management()
{
    if (g_sessionManagementConnected || !qApp) {
        return g_sessionManagementConnected;
    }
    const QMetaObject::Connection commitConnection = QObject::connect(
        qApp,
        &QGuiApplication::commitDataRequest,
        qApp,
        [](QSessionManager &sessionManager) {
            sessionManager.setRestartHint(QSessionManager::RestartNever);
        });
    const QMetaObject::Connection saveConnection = QObject::connect(
        qApp,
        &QGuiApplication::saveStateRequest,
        qApp,
        [](QSessionManager &sessionManager) {
            sessionManager.setRestartHint(QSessionManager::RestartNever);
        });
    g_sessionManagementConnected = bool(commitConnection) && bool(saveConnection);
    if (g_sessionManagementConnected) {
        qCInfo(SPECTACLE_LOG).noquote()
            << "SPECTACLE_SESSION_MANAGEMENT disabled=1 restart_hint=RestartNever";
    }
    return g_sessionManagementConnected;
}

bool spectacle_qt_session_management_connected()
{
    return g_sessionManagementConnected;
}

int spectacle_qt_session_restart_hint()
{
    return int(QSessionManager::RestartNever);
}

void spectacle_qt_log_message(int level, const QString &message)
{
    switch (level) {
    case 0:
        qCDebug(SPECTACLE_LOG).noquote() << message;
        break;
    case 1:
        qCInfo(SPECTACLE_LOG).noquote() << message;
        break;
    case 3:
        qCCritical(SPECTACLE_LOG).noquote() << message;
        break;
    case 2:
    default:
        qCWarning(SPECTACLE_LOG).noquote() << message;
        break;
    }
}

void spectacle_qt_configure_logging()
{
    const QByteArray env = qgetenv("SPECTACLE_LOG").trimmed().toLower();
    if (env == "debug" || env == "all" || env == "1" || env == "true") {
        QLoggingCategory::setFilterRules(
            QStringLiteral("spectacle.debug=true\nspectacle.info=true"));
    } else if (env == "info" || env == "warning" || env == "warn") {
        QLoggingCategory::setFilterRules(
            QStringLiteral("spectacle.debug=false\nspectacle.info=true"));
    } else if (env == "0" || env == "false" || env == "off") {
        QLoggingCategory::setFilterRules(
            QStringLiteral("spectacle.debug=false\nspectacle.info=false"));
    }
    qCInfo(SPECTACLE_LOG).noquote()
        << "SPECTACLE_LOG_CATEGORY name=" << SPECTACLE_LOG().categoryName()
        << "env=" << (env.isEmpty() ? QByteArrayLiteral("default") : env)
        << "debug_enabled=" << SPECTACLE_LOG().isDebugEnabled();
}

bool spectacle_qt_capture_activation_token()
{
    const QByteArray token = qgetenv("XDG_ACTIVATION_TOKEN");
    if (token.isEmpty()) {
        return false;
    }
    CaptureWindow::setActivationToken(token);
    return true;
}

bool spectacle_qt_has_activation_token()
{
    return CaptureWindow::hasActivationToken();
}

QByteArray spectacle_qt_last_applied_activation_token()
{
    return CaptureWindow::lastAppliedActivationToken();
}

bool spectacle_qt_main_capture_activation_token()
{
    return spectacle_qt_capture_activation_token();
}
