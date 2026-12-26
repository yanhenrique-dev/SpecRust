#include "core_factory.h"

#include <QList>
#include <QMetaObject>
#include <QObject>
#include <QPointer>
#include <QVariantMap>

#include "export_shim.h"
#include "spectacle-qt/src/core.cxxqt.h"

namespace {
QList<QPointer<QObject>> g_captureModeModels;
QList<QPointer<QObject>> g_recordingModeModels;
QList<QPointer<QObject>> g_videoFormatModels;
QPointer<QObject> g_inlineMessageModel;
QPointer<QObject> g_exportManager;
QPointer<QObject> g_spectacleCore;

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
