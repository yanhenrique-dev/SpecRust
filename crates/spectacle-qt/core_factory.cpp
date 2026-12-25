#include "core_factory.h"

#include <QList>
#include <QMetaObject>
#include <QObject>
#include <QPointer>

#include "spectacle-qt/src/core.cxxqt.h"

namespace {
QList<QPointer<QObject>> g_captureModeModels;
QList<QPointer<QObject>> g_recordingModeModels;
QPointer<QObject> g_inlineMessageModel;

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

void spectacle_qt_broadcast_capture_modes(int modes)
{
    broadcastModes(g_captureModeModels, "setGrabModes", modes);
}

void spectacle_qt_broadcast_recording_modes(int modes)
{
    broadcastModes(g_recordingModeModels, "setRecordingModes", modes);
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
