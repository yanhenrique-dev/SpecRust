#include "recording_shim.h"
#include "core_factory.h"
#include "capture_window.h"

#include <QCoreApplication>
#include <QCursor>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QMetaObject>
#include <QMovie>
#include <QObject>
#include <QPixmap>
#include <QPointer>
#include <QScreen>
#include <QStringList>
#include <QTimer>
#include <QWindow>
#include <memory>

#ifdef SPECTACLE_QT_KPIPEWIRE
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <PipeWireRecord>
#include <pipewirebaseencodedstream.h>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KStatusNotifierItem>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KNotification>
#pragma GCC diagnostic pop
#endif

namespace {
thread_local int g_recordingNotificationCount = 0;
thread_local QString g_recordingLastEvent;
thread_local QString g_recordingLastTitle;
thread_local QString g_recordingLastText;
thread_local bool g_recordingTrayActive = false;
thread_local QString g_recordingTrayTitle;
thread_local QString g_recordingTraySubtitle;
QString g_recordingTrayIconMode;
QString g_recordingTrayIconName;
bool g_recordingTrayFallbackMessage = false;
int g_recordingTrayState = 0;
int g_recordingMinimizedCount = 0;
QStringList g_recordingMinimizedNames;
bool g_recordingLockerActive = false;

#ifdef SPECTACLE_QT_KPIPEWIRE
struct KpipewireRecorderHolder {
    KpipewireRecorderHolder()
        : record(new PipeWireRecord())
    {
    }
    ~KpipewireRecorderHolder() { delete record; }
    PipeWireRecord *record = nullptr;
};

PipeWireBaseEncodedStream::Encoder nativeEncoder(int encoder)
{
    switch (encoder) {
    case 1:
        return PipeWireBaseEncodedStream::VP9;
    case 2:
        return PipeWireBaseEncodedStream::H264Main;
    case 3:
        return PipeWireBaseEncodedStream::H264Baseline;
    case 4:
        return PipeWireBaseEncodedStream::WebP;
    case 5:
        return PipeWireBaseEncodedStream::Gif;
    default:
        return PipeWireBaseEncodedStream::NoEncoder;
    }
}

int suggestedEncodersMask()
{
    static const int mask = [] {
        int result = 0;
        PipeWireRecord record;
        const auto encoders = record.suggestedEncoders();
        for (auto encoder : encoders) {
            switch (encoder) {
            case PipeWireBaseEncodedStream::VP9:
                result |= 1 << 0;
                break;
            case PipeWireBaseEncodedStream::H264Main:
                result |= 1 << 1;
                break;
            case PipeWireBaseEncodedStream::H264Baseline:
                result |= 1 << 2;
                break;
            case PipeWireBaseEncodedStream::WebP:
                result |= 1 << 3;
                break;
            case PipeWireBaseEncodedStream::Gif:
                result |= 1 << 4;
                break;
            default:
                break;
            }
        }
        return result;
    }();
    return mask;
}
#endif

void recordNotification(const QString &event, const QString &title, const QString &text)
{
    g_recordingNotificationCount += 1;
    g_recordingLastEvent = event;
    g_recordingLastTitle = title;
    g_recordingLastText = text;
}

#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
QPointer<KNotification> g_startedNotification;
QPointer<KNotification> g_saveInProgressNotification;
#endif

void sendRecordingNotification(const QString &event,
                               const QString &title,
                               const QString &text,
                               int timeoutMs)
{
    recordNotification(event, title, text);
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    if (!qEnvironmentVariableIsEmpty("DBUS_SESSION_BUS_ADDRESS")) {
        auto *notification = new KNotification(event, KNotification::CloseOnTimeout, nullptr);
        notification->setComponentName(QStringLiteral("spectacle"));
        notification->setTitle(title);
        notification->setText(text);
        QTimer::singleShot(timeoutMs, notification, &QObject::deleteLater);
        if (event == QStringLiteral("recordingStarted")) {
            g_startedNotification = notification;
        } else if (event == QStringLiteral("recordingSaveInProgress")) {
            g_saveInProgressNotification = notification;
        }
        notification->sendEvent();
    }
#else
    Q_UNUSED(timeoutMs);
#endif
}

#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
std::unique_ptr<KStatusNotifierItem> g_recordingTray;
QPointer<QObject> g_recordingTrayOwner;
QMovie *g_recordingStartedMovie = nullptr;
QMovie *g_recordingPulseMovie = nullptr;
#endif

QString recordingIconDir()
{
    const QByteArray envDir = qgetenv("SPECTACLE_RECORDING_ICON_DIR");
    if (!envDir.isEmpty()) {
        return QString::fromLocal8Bit(envDir);
    }
    QStringList candidates;
    candidates << QStringLiteral("/usr/share/icons/hicolor/256x256/status");
    candidates << QCoreApplication::applicationDirPath()
                      + QStringLiteral("/../share/icons/hicolor/256x256/status");
    QDir dir(QCoreApplication::applicationDirPath());
    for (int i = 0; i < 6; ++i) {
        candidates << dir.filePath(QStringLiteral("packaging/icons/hicolor/256x256/status"));
        if (!dir.cdUp()) {
            break;
        }
    }
    dir = QDir::current();
    for (int i = 0; i < 6; ++i) {
        candidates << dir.filePath(QStringLiteral("packaging/icons/hicolor/256x256/status"));
        if (!dir.cdUp()) {
            break;
        }
    }
    for (const QString &candidate : candidates) {
        if (QFileInfo::exists(candidate + QStringLiteral("/256-status-media-recording.webp"))) {
            return candidate;
        }
    }
    return QString();
}

QString recordingIconPath(const QString &fileName)
{
    const QString dir = recordingIconDir();
    if (dir.isEmpty()) {
        return QString();
    }
    const QString path = QDir(dir).filePath(fileName);
    return QFileInfo::exists(path) ? path : QString();
}

void stopTrayIconAnimation()
{
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
    if (g_recordingStartedMovie) {
        g_recordingStartedMovie->stop();
        delete g_recordingStartedMovie;
        g_recordingStartedMovie = nullptr;
    }
    if (g_recordingPulseMovie) {
        g_recordingPulseMovie->stop();
        delete g_recordingPulseMovie;
        g_recordingPulseMovie = nullptr;
    }
#endif
    g_recordingTrayIconMode.clear();
    g_recordingTrayIconName.clear();
    g_recordingTrayFallbackMessage = false;
}

void setupTrayIconAnimation()
{
    stopTrayIconAnimation();
    const bool forceNoWebp = qEnvironmentVariableIsSet("SPECTACLE_RECORD_NO_WEBP_SUPPORT");
    const bool supported = !forceNoWebp && QMovie::supportedFormats().contains(QStringLiteral("webp"));
    const QString startedPath = recordingIconPath(QStringLiteral("256-status-media-recording-started.webp"));
    const QString pulsePath = recordingIconPath(QStringLiteral("256-status-media-recording-pulse.webp"));
    const QString staticPath = recordingIconPath(QStringLiteral("256-status-media-recording.webp"));
    if (!supported || startedPath.isEmpty() || pulsePath.isEmpty() || staticPath.isEmpty()) {
        g_recordingTrayIconMode = QStringLiteral("fallback");
        g_recordingTrayIconName = QStringLiteral("media-record");
        g_recordingTrayFallbackMessage = true;
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
        if (g_recordingTray) {
            g_recordingTray->setIconByName(QStringLiteral("media-record"));
            g_recordingTray->showMessage(
                spectacle_qt_i18n_text(QStringLiteral("missing webp support notification title"),
                                       QStringLiteral("WebP support is missing.")),
                spectacle_qt_i18n_text(
                    QStringLiteral("missing webp support notification message"),
                    QStringLiteral("Please install Qt Image Formats to get animated system tray icons for Spectacle, and then report this packaging issue to your distributor.")),
                QStringLiteral("dialog-warning"),
                4000);
        }
#endif
        qWarning().noquote() << "RECORDING_EVENT tray_icon mode=fallback name=media-record";
        return;
    }
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
    if (!g_recordingTray) {
        return;
    }
    g_recordingTrayIconMode = QStringLiteral("started");
    g_recordingTrayIconName = QStringLiteral("256-status-media-recording-started.webp");
    g_recordingStartedMovie = new QMovie(startedPath, QByteArray(), g_recordingTray.get());
    g_recordingStartedMovie->setCacheMode(QMovie::CacheAll);
    QObject::connect(g_recordingStartedMovie,
                     &QMovie::frameChanged,
                     g_recordingTray.get(),
                     [](int) {
                         if (g_recordingStartedMovie && g_recordingTray) {
                             g_recordingTray->setIconByPixmap(g_recordingStartedMovie->currentPixmap());
                         }
                     });
    QObject::connect(g_recordingStartedMovie,
                     &QMovie::finished,
                     g_recordingTray.get(),
                     [pulsePath, staticPath]() {
                         if (g_recordingStartedMovie) {
                             g_recordingStartedMovie->stop();
                             g_recordingStartedMovie->deleteLater();
                             g_recordingStartedMovie = nullptr;
                         }
                         if (!g_recordingTray || !g_recordingTrayActive) {
                             return;
                         }
                         g_recordingTrayIconMode = QStringLiteral("pulse");
                         g_recordingTrayIconName =
                             QStringLiteral("256-status-media-recording-pulse.webp");
                         g_recordingPulseMovie = new QMovie(pulsePath, QByteArray(), g_recordingTray.get());
                         g_recordingPulseMovie->setCacheMode(QMovie::CacheAll);
                         QObject::connect(g_recordingPulseMovie,
                                          &QMovie::frameChanged,
                                          g_recordingTray.get(),
                                          [](int) {
                                              if (g_recordingPulseMovie && g_recordingTray) {
                                                  g_recordingTray->setIconByPixmap(
                                                      g_recordingPulseMovie->currentPixmap());
                                              }
                                          });
                         QObject::connect(g_recordingPulseMovie,
                                          &QMovie::finished,
                                          g_recordingTray.get(),
                                          [staticPath]() {
                                              if (!g_recordingPulseMovie || !g_recordingTray) {
                                                  return;
                                              }
                                              const int frames = qMax(1, g_recordingPulseMovie->frameCount());
                                              const int frameDelay =
                                                  qMax(1, g_recordingPulseMovie->nextFrameDelay());
                                              const double speed =
                                                  qMax(1, g_recordingPulseMovie->speed()) / 100.0;
                                              const int restartDelay =
                                                  qMax(100, int(frameDelay * frames / speed / 2.0));
                                              g_recordingPulseMovie->stop();
                                              g_recordingTrayIconMode = QStringLiteral("static");
                                              g_recordingTrayIconName =
                                                  QStringLiteral("256-status-media-recording.webp");
                                              g_recordingTray->setIconByPixmap(QPixmap(staticPath));
                                              QTimer::singleShot(
                                                  restartDelay,
                                                  g_recordingTray.get(),
                                                  []() {
                                                      if (g_recordingTrayActive && g_recordingTray
                                                          && g_recordingPulseMovie) {
                                                          g_recordingTrayIconMode =
                                                              QStringLiteral("pulse");
                                                          g_recordingTrayIconName = QStringLiteral(
                                                              "256-status-media-recording-pulse.webp");
                                                          g_recordingPulseMovie->start();
                                                      }
                                                  });
                                          });
                         g_recordingPulseMovie->start();
                     });
    g_recordingStartedMovie->start();
#endif
    qInfo().noquote() << "RECORDING_EVENT tray_icon mode=started name=256-status-media-recording-started.webp";
}

void ensureTray()
{
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
    if (!g_recordingTray) {
        g_recordingTray = std::make_unique<KStatusNotifierItem>();
        g_recordingTray->setStatus(KStatusNotifierItem::Active);
        g_recordingTray->setCategory(KStatusNotifierItem::SystemServices);
        g_recordingTray->setStandardActionsEnabled(false);
        QObject::connect(g_recordingTray.get(),
                         &KStatusNotifierItem::activateRequested,
                         g_recordingTray.get(),
                         [] {
                             if (g_recordingTrayOwner) {
                                 QMetaObject::invokeMethod(g_recordingTrayOwner.data(),
                                                           "finishRecording",
                                                           Qt::DirectConnection);
                             }
                         });
    }
#endif
}
} // namespace

bool spectacle_qt_kpipewire_available()
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    return true;
#else
    return false;
#endif
}

int spectacle_qt_kpipewire_suggested_encoders_mask()
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    return suggestedEncodersMask();
#else
    return 0;
#endif
}

std::size_t spectacle_qt_kpipewire_create()
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    return reinterpret_cast<std::size_t>(new KpipewireRecorderHolder());
#else
    return 0;
#endif
}

void spectacle_qt_kpipewire_destroy(std::size_t handle)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    delete reinterpret_cast<KpipewireRecorderHolder *>(handle);
#else
    Q_UNUSED(handle);
#endif
}

int spectacle_qt_kpipewire_state(std::size_t handle)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    auto *holder = reinterpret_cast<KpipewireRecorderHolder *>(handle);
    return holder ? static_cast<int>(holder->record->state()) : 0;
#else
    Q_UNUSED(handle);
    return 0;
#endif
}

void spectacle_qt_kpipewire_configure(std::size_t handle,
                                      const QString &output,
                                      std::int32_t encoder,
                                      bool system_audio,
                                      bool microphone,
                                      std::int32_t max_pending_frames,
                                      std::uint32_t node_id,
                                      std::uint64_t object_serial)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    auto *holder = reinterpret_cast<KpipewireRecorderHolder *>(handle);
    if (!holder) {
        return;
    }
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
    holder->record->setOutput(output);
    holder->record->setEncoder(nativeEncoder(encoder));
    holder->record->setRecordSystemAudio(system_audio);
    holder->record->setRecordMicrophone(microphone);
    holder->record->setMaxPendingFrames(max_pending_frames);
    holder->record->setNodeId(node_id);
    if (object_serial != 0) {
        holder->record->setObjectSerial(object_serial);
    }
#pragma GCC diagnostic pop
#else
    Q_UNUSED(handle);
    Q_UNUSED(output);
    Q_UNUSED(encoder);
    Q_UNUSED(system_audio);
    Q_UNUSED(microphone);
    Q_UNUSED(max_pending_frames);
    Q_UNUSED(node_id);
    Q_UNUSED(object_serial);
#endif
}

void spectacle_qt_kpipewire_start(std::size_t handle)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    if (auto *holder = reinterpret_cast<KpipewireRecorderHolder *>(handle)) {
        holder->record->start();
    }
#else
    Q_UNUSED(handle);
#endif
}

void spectacle_qt_kpipewire_stop(std::size_t handle)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    if (auto *holder = reinterpret_cast<KpipewireRecorderHolder *>(handle)) {
        holder->record->stop();
    }
#else
    Q_UNUSED(handle);
#endif
}

void spectacle_qt_kpipewire_set_max_pending(std::size_t handle, std::int32_t frames)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    if (auto *holder = reinterpret_cast<KpipewireRecorderHolder *>(handle)) {
        holder->record->setMaxPendingFrames(frames);
    }
#else
    Q_UNUSED(handle);
    Q_UNUSED(frames);
#endif
}

bool spectacle_qt_kpipewire_is_recording_audio(std::size_t handle)
{
#ifdef SPECTACLE_QT_KPIPEWIRE
    auto *holder = reinterpret_cast<KpipewireRecorderHolder *>(handle);
    if (!holder) {
        return false;
    }
    return holder->record->recordSystemAudio() || holder->record->recordMicrophone();
#else
    Q_UNUSED(handle);
    return false;
#endif
}

QString spectacle_qt_recording_screens_json()
{
    QStringList lines;
    const auto screens = QGuiApplication::screens();
    for (int i = 0; i < screens.size(); ++i) {
        QScreen *screen = screens.at(i);
        if (!screen) {
            continue;
        }
        const QRect geometry = screen->geometry();
        lines.append(QStringLiteral("%1\t%2\t%3\t%4\t%5\t%6\t%7")
                         .arg(screen->name())
                         .arg(geometry.x())
                         .arg(geometry.y())
                         .arg(geometry.width())
                         .arg(geometry.height())
                         .arg(screen->devicePixelRatio())
                         .arg(i));
    }
    return lines.join(QChar('\n'));
}

int spectacle_qt_recording_cursor_x()
{
    return QCursor::pos().x();
}

int spectacle_qt_recording_cursor_y()
{
    return QCursor::pos().y();
}

void spectacle_qt_recording_timer_start(std::size_t ownerAddress, std::int32_t interval_ms)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (!owner) {
        return;
    }
    spectacle_qt_recording_timer_stop(ownerAddress);
    auto *timer = new QTimer(owner);
    timer->setObjectName(QStringLiteral("spectacleRecordingTimer"));
    QObject::connect(timer, &QTimer::timeout, owner, [owner]() {
        static const QByteArray method = QByteArrayLiteral("recordingTick");
        QMetaObject::invokeMethod(owner,
                                  method.constData(),
                                  Qt::DirectConnection);
    });
    timer->start(qMax(1, interval_ms));
}

void spectacle_qt_recording_timer_stop(std::size_t ownerAddress)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (!owner) {
        return;
    }
    if (auto *timer = owner->findChild<QTimer *>(QStringLiteral("spectacleRecordingTimer"))) {
        timer->stop();
        timer->deleteLater();
    }
}

void spectacle_qt_recording_notify_started(bool with_audio)
{
    const QString title = with_audio
        ? spectacle_qt_i18n_text(QStringLiteral("recording notification title"),
                                 QStringLiteral("Spectacle is Recording with Sound"))
        : spectacle_qt_i18n_text(QStringLiteral("recording notification title"),
                                 QStringLiteral("Spectacle is Recording"));
    const QString text = spectacle_qt_i18n_text(
        QStringLiteral("recording notification message without shortcut"),
        QStringLiteral("To finish the recording, click the pulsing red System Tray icon."));
    sendRecordingNotification(QStringLiteral("recordingStarted"), title, text, 4000);
}

void spectacle_qt_recording_notify_save_in_progress()
{
    sendRecordingNotification(QStringLiteral("recordingSaveInProgress"),
                              spectacle_qt_i18n_text(QStringLiteral("recording notification title"),
                                                     QStringLiteral("Spectacle is Finishing the Recording")),
                              spectacle_qt_i18n_text(QStringLiteral("recording notification message"),
                                                     QStringLiteral("Please wait")),
                              10000);
}

void spectacle_qt_recording_notification_state(std::int32_t state)
{
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    if (state != 1 && g_startedNotification) {
        g_startedNotification->close();
        g_startedNotification.clear();
    }
    if (state != 2 && g_saveInProgressNotification) {
        g_saveInProgressNotification->close();
        g_saveInProgressNotification.clear();
    }
#else
    Q_UNUSED(state);
#endif
}

int spectacle_qt_recording_notification_count()
{
    return g_recordingNotificationCount;
}

QString spectacle_qt_recording_last_notification_event()
{
    return g_recordingLastEvent;
}

QString spectacle_qt_recording_last_notification_title()
{
    return g_recordingLastTitle;
}

QString spectacle_qt_recording_last_notification_text()
{
    return g_recordingLastText;
}

void spectacle_qt_recording_tray_update(std::size_t ownerAddress,
                                        std::int32_t state,
                                        bool with_audio,
                                        const QString &subtitle)
{
    if (state == 1 || state == 2) {
        g_recordingTrayActive = true;
        if (state == 1) {
            g_recordingTrayTitle = with_audio
                ? spectacle_qt_i18n_text(QStringLiteral("@info:tooltip title for recording tray icon"),
                                         QStringLiteral("Spectacle is Recording with Sound"))
                : spectacle_qt_i18n_text(QStringLiteral("@info:tooltip title for recording tray icon"),
                                         QStringLiteral("Spectacle is Recording"));
        } else {
            g_recordingTrayTitle = spectacle_qt_i18n_text(
                QStringLiteral("@info:tooltip title for rendering tray icon"),
                QStringLiteral("Spectacle is Finishing the Recording"));
        }
        g_recordingTraySubtitle = subtitle;
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
        if (ownerAddress != 0) {
            g_recordingTrayOwner = reinterpret_cast<QObject *>(ownerAddress);
        }
        ensureTray();
        if (g_recordingTray) {
            g_recordingTray->setToolTipTitle(g_recordingTrayTitle);
            g_recordingTray->setToolTipSubTitle(subtitle);
        }
#endif
        if (state == 1 && g_recordingTrayState != 1) {
            setupTrayIconAnimation();
        }
        g_recordingTrayState = state;
    } else {
        g_recordingTrayActive = false;
        g_recordingTrayTitle.clear();
        g_recordingTraySubtitle.clear();
        g_recordingTrayState = 0;
        stopTrayIconAnimation();
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
        g_recordingStartedMovie = nullptr;
        g_recordingPulseMovie = nullptr;
        g_recordingTray.reset();
        g_recordingTrayOwner = nullptr;
#endif
    }
}

bool spectacle_qt_recording_tray_active()
{
    return g_recordingTrayActive;
}

QString spectacle_qt_recording_tray_title()
{
    return g_recordingTrayTitle;
}

QString spectacle_qt_recording_tray_subtitle()
{
    return g_recordingTraySubtitle;
}
QString spectacle_qt_recording_tray_icon_mode()
{
    return g_recordingTrayIconMode;
}

QString spectacle_qt_recording_tray_icon_name()
{
    return g_recordingTrayIconName;
}

bool spectacle_qt_recording_tray_fallback_message()
{
    return g_recordingTrayFallbackMessage;
}

bool spectacle_qt_recording_webp_supported()
{
    return QMovie::supportedFormats().contains(QStringLiteral("webp"));
}

void spectacle_qt_recording_tray_activate()
{
#ifdef SPECTACLE_QT_KF6_STATUSNOTIFIER
    if (g_recordingTray) {
        qInfo().noquote() << "RECORDING_EVENT tray_activate";
        QMetaObject::invokeMethod(g_recordingTray.get(),
                                  "activateRequested",
                                  Qt::DirectConnection,
                                  Q_ARG(bool, false),
                                  Q_ARG(QPoint, QPoint()));
        return;
    }
#endif
    if (g_recordingTrayOwner) {
        qInfo().noquote() << "RECORDING_EVENT tray_activate owner";
        QMetaObject::invokeMethod(g_recordingTrayOwner.data(),
                                  "finishRecording",
                                  Qt::DirectConnection);
    }
}

QString spectacle_qt_recording_platform_name()
{
    return QGuiApplication::platformName();
}

QString spectacle_qt_recording_desktop_file()
{
    return QGuiApplication::desktopFileName();
}

void spectacle_qt_recording_minimize_intersecting(int x, int y, int width, int height)
{
    g_recordingMinimizedCount = 0;
    g_recordingMinimizedNames.clear();
    if (width <= 0 || height <= 0) {
        return;
    }
    const QRect rect(x, y, width, height);
    const auto windows = QGuiApplication::allWindows();
    for (QWindow *window : windows) {
        if (!window || !window->isVisible() || window->visibility() == QWindow::Minimized) {
            continue;
        }
        // Nunca minimiza as próprias janelas do Spectacle (REC-10).
        if (qobject_cast<CaptureWindow *>(window)) {
            continue;
        }
        if (!rect.intersects(window->frameGeometry())) {
            continue;
        }
        if (window->visibility() == QWindow::FullScreen) {
            window->setVisible(false);
        }
        window->showMinimized();
        ++g_recordingMinimizedCount;
        g_recordingMinimizedNames.append(window->title());
    }
    qInfo().noquote() << "RECORDING_EVENT minimize rect="
                      << QStringLiteral("%1,%2 %3x%4").arg(x).arg(y).arg(width).arg(height)
                      << "count=" << g_recordingMinimizedCount
                      << "names=" << g_recordingMinimizedNames.join(QStringLiteral("|"));
}

int spectacle_qt_recording_minimized_count()
{
    return g_recordingMinimizedCount;
}

QString spectacle_qt_recording_minimized_names()
{
    return g_recordingMinimizedNames.join(QStringLiteral("|"));
}

void spectacle_qt_recording_reset_minimized_log()
{
    g_recordingMinimizedCount = 0;
    g_recordingMinimizedNames.clear();
}

void spectacle_qt_recording_locker_set(bool active)
{
    if (g_recordingLockerActive == active) {
        return;
    }
    g_recordingLockerActive = active;
    if (active) {
        spectacle_qt_core_hold_event_loop();
    } else {
        spectacle_qt_core_release_event_loop();
    }
    qInfo().noquote() << "RECORDING_EVENT locker active=" << active;
}

bool spectacle_qt_recording_locker_active()
{
    return g_recordingLockerActive;
}
