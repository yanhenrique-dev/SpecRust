#include "ocr_shim.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QImage>
#include <QMetaObject>
#include <QPointer>
#include <QTimer>
#include <QUrl>
#include <QVariantMap>
#include <algorithm>
#include <chrono>
#include <condition_variable>
#include <cstdlib>
#include <deque>
#include <memory>
#include <mutex>
#include <thread>
#include <vector>

#include "core_factory.h"
#include "export_shim.h"

#ifdef SPECTACLE_QT_TESSERACT
#include <tesseract/baseapi.h>
#include <tesseract/resultiterator.h>
#endif

#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KNotification>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_KIO
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KIO/OpenUrlJob>
#pragma GCC diagnostic pop
#endif

namespace {

constexpr int kDefaultOcrTimeoutMs = 30000;

struct Request {
    enum class Kind { Init, SetLanguages, Process } kind;
    QStringList languages;
    QImage image;
    bool fake = false;
    QString fakeText;
    bool fakeSuccess = true;
    int fakeDelayMs = 0;
};

struct WorkerState {
    std::mutex mutex;
    std::condition_variable cv;
    std::deque<Request> queue;
    std::thread thread;
    bool started = false;
    bool stop = false;
    bool fakeEnabled = false;
    QString fakeText;
    bool fakeSuccess = true;
    int fakeDelayMs = 0;

    ~WorkerState()
    {
        {
            std::lock_guard<std::mutex> lock(mutex);
            stop = true;
        }
        cv.notify_all();
        if (thread.joinable()) {
            thread.join();
        }
    }
};

WorkerState &workerState()
{
    // Intencionalmente imortal: em probes/binários que chamam exit() sem
    // destruir o QCoreApplication, o worker fica bloqueado no cv e não toca
    // no Tesseract durante os destrutores estáticos (evita double-free no
    // ObjectCache do Tesseract). O shutdown explícito continua disponível.
    static WorkerState *state = new WorkerState();
    return *state;
}

QTimer *g_timeoutTimer = nullptr;
int g_timeoutOverrideMs = 0;
int g_notificationCount = 0;
QString g_lastNotificationEvent;
QString g_lastNotificationTitle;
QString g_lastNotificationText;
QString g_lastTempPath;
bool g_fakeTextEditor = false;
int g_textEditorLaunchCount = 0;
QString g_lastTextEditorUrl;
QString g_lastTextEditorText;
QString g_lastTextEditorStartupId;
bool g_lastTextEditorDeleteTemp = false;
QString g_lastNotificationActionLabel;
QString g_lastNotificationSourceText;
bool g_lastNotificationHasAction = false;
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
QPointer<KNotificationAction> g_lastNotificationAction;
#endif

QStringList normalizeAvailable(const QStringList &languages)
{
    QStringList result;
    for (const QString &language : languages) {
        const QString code = language.trimmed();
        if (code.isEmpty() || code == QStringLiteral("osd") || code == QStringLiteral("equ")) {
            continue;
        }
        if (!result.contains(code)) {
            result.append(code);
        }
    }
    std::sort(result.begin(), result.end());
    return result;
}

QStringList filterValidLanguages(const QStringList &requested, const QStringList &available)
{
    QStringList valid;
    for (const QString &language : requested) {
        if (language == QStringLiteral("osd") || language == QStringLiteral("equ")) {
            continue;
        }
        if (!available.contains(language)) {
            continue;
        }
        if (!valid.contains(language)) {
            valid.append(language);
        }
    }
    if (valid.size() > 4) {
        valid = valid.mid(0, 4);
    }
    return valid;
}

template<typename F>
void postToMain(F &&fn)
{
    QCoreApplication *app = QCoreApplication::instance();
    if (!app) {
        return;
    }
    QMetaObject::invokeMethod(app, std::forward<F>(fn), Qt::QueuedConnection);
}

void stopTimeoutTimerOnMain()
{
    if (g_timeoutTimer) {
        g_timeoutTimer->stop();
    }
}

void startTimeoutTimerOnMain()
{
    const int interval =
        g_timeoutOverrideMs > 0 ? g_timeoutOverrideMs : spectacle_qt_ocr_timeout_ms();
    if (!g_timeoutTimer) {
        g_timeoutTimer = new QTimer();
        g_timeoutTimer->setSingleShot(true);
        QObject::connect(g_timeoutTimer, &QTimer::timeout, []() {
            spectacle_qt_core_ocr_timeout();
        });
    }
    g_timeoutTimer->setInterval(interval);
    g_timeoutTimer->start();
}

#ifdef SPECTACLE_QT_TESSERACT
struct TessWorker {
    std::unique_ptr<tesseract::TessBaseAPI> api;
    QStringList available;
    QStringList active;

    ~TessWorker()
    {
        if (api) {
            api->End();
        }
    }

    bool setupAvailableLanguages()
    {
        available.clear();
        if (!api) {
            return false;
        }
        std::vector<std::string> languages;
        api->GetAvailableLanguagesAsVector(&languages);
        for (const std::string &language : languages) {
            const QString code = QString::fromStdString(language);
            if (!code.isEmpty() && !available.contains(code)) {
                available.append(code);
            }
        }
        std::sort(available.begin(), available.end());
        return !normalizeAvailable(available).isEmpty();
    }

    QStringList fallbackLanguages() const
    {
        const QStringList normalized = normalizeAvailable(available);
        if (normalized.isEmpty()) {
            return {};
        }
        return {normalized.first()};
    }

    bool applyLanguages(const QStringList &languages)
    {
        if (!api || languages.isEmpty()) {
            return false;
        }
        const QStringList valid = filterValidLanguages(languages, normalizeAvailable(available));
        if (valid.isEmpty()) {
            return false;
        }
        if (valid == active) {
            return true;
        }

        const char *datapath = api->GetDatapath();
        const QString tessdataPath = datapath ? QString::fromUtf8(datapath) : QString();
        if (tessdataPath.isEmpty()) {
            return false;
        }
        const QDir tessdataDir(tessdataPath);
        for (const QString &language : valid) {
            if (!QFile::exists(tessdataDir.filePath(language + QStringLiteral(".traineddata")))) {
                return false;
            }
        }

        api->End();
        const QByteArray languageData = valid.join(QStringLiteral("+")).toUtf8();
        if (api->Init(nullptr, languageData.constData()) != 0) {
            active.clear();
            return false;
        }
        api->SetPageSegMode(tesseract::PSM_AUTO);
        active = valid;
        return true;
    }

    void init(const QStringList &configured)
    {
        bool success = false;
        QStringList availableOut;
        QStringList activeOut;

        api = std::make_unique<tesseract::TessBaseAPI>();
        if (api->Init(nullptr, nullptr) != 0) {
            api.reset();
        } else if (setupAvailableLanguages()) {
            QStringList initial;
            for (const QString &language : configured) {
                if (language != QStringLiteral("osd") && available.contains(language)
                    && !initial.contains(language)) {
                    initial.append(language);
                }
            }
            if (initial.isEmpty()) {
                initial = fallbackLanguages();
            }
            if (!initial.isEmpty() && applyLanguages(initial)) {
                success = true;
                availableOut = available;
                activeOut = active;
            }
        }

        if (!success) {
            if (api) {
                api->End();
                api.reset();
            }
            availableOut.clear();
            activeOut.clear();
        }
        postToMain([success, availableOut, activeOut]() {
            spectacle_qt_core_ocr_init_finished(success, availableOut, activeOut);
        });
    }

    void setLanguages(const QStringList &languages)
    {
        const bool success = applyLanguages(languages);
        const QStringList activeOut = active;
        postToMain([activeOut, success]() {
            spectacle_qt_core_ocr_languages_changed(activeOut, success);
        });
    }

    void processImage(const Request &request)
    {
        if (request.fake) {
            if (request.fakeDelayMs > 0) {
                std::this_thread::sleep_for(std::chrono::milliseconds(request.fakeDelayMs));
            }
            const QStringList valid =
                filterValidLanguages(request.languages, normalizeAvailable(available));
            if (!valid.isEmpty()) {
                active = valid;
            }
            const QString text = request.fakeText;
            const bool success = request.fakeSuccess;
            const QStringList activeOut = active;
            postToMain([text, activeOut, success]() {
                stopTimeoutTimerOnMain();
                spectacle_qt_core_ocr_image_processed(text, activeOut, success);
            });
            return;
        }

        if (!api || request.image.isNull()) {
            const QStringList activeOut = active;
            postToMain([activeOut]() {
                stopTimeoutTimerOnMain();
                spectacle_qt_core_ocr_image_processed(QString(), activeOut, false);
            });
            return;
        }

        if (!applyLanguages(request.languages)) {
            const QStringList activeOut = active;
            postToMain([activeOut]() {
                stopTimeoutTimerOnMain();
                spectacle_qt_core_ocr_image_processed(QString(), activeOut, false);
            });
            return;
        }

        QImage rgbImage = request.image.convertToFormat(QImage::Format_RGB888);
        api->SetImage(rgbImage.bits(), rgbImage.width(), rgbImage.height(), 3, rgbImage.bytesPerLine());
        if (api->Recognize(nullptr) != 0) {
            const QStringList activeOut = active;
            postToMain([activeOut]() {
                stopTimeoutTimerOnMain();
                spectacle_qt_core_ocr_image_processed(QString(), activeOut, false);
            });
            return;
        }

        QStringList lines;
        tesseract::ResultIterator *iterator = api->GetIterator();
        if (iterator) {
            do {
                char *lineText = iterator->GetUTF8Text(tesseract::RIL_TEXTLINE);
                if (lineText != nullptr) {
                    const QString line = QString::fromUtf8(lineText).trimmed();
                    if (!line.isEmpty()) {
                        lines.append(line);
                    }
                    delete[] lineText;
                }
            } while (iterator->Next(tesseract::RIL_TEXTLINE) != 0);
            delete iterator;
        }
        const QString result = lines.join(QLatin1Char('\n')).trimmed();
        const QStringList activeOut = active;
        postToMain([result, activeOut]() {
            stopTimeoutTimerOnMain();
            spectacle_qt_core_ocr_image_processed(result, activeOut, true);
        });
    }
};
#endif

void workerLoop()
{
    WorkerState &state = workerState();
#ifdef SPECTACLE_QT_TESSERACT
    TessWorker tess;
#endif
    while (true) {
        Request request;
        {
            std::unique_lock<std::mutex> lock(state.mutex);
            state.cv.wait(lock, [&state]() { return state.stop || !state.queue.empty(); });
            if (state.stop && state.queue.empty()) {
                break;
            }
            request = std::move(state.queue.front());
            state.queue.pop_front();
        }

        switch (request.kind) {
        case Request::Kind::Init:
#ifdef SPECTACLE_QT_TESSERACT
            tess.init(request.languages);
#else
            Q_UNUSED(request);
            postToMain([]() {
                spectacle_qt_core_ocr_init_finished(false, QStringList(), QStringList());
            });
#endif
            break;
        case Request::Kind::SetLanguages:
#ifdef SPECTACLE_QT_TESSERACT
            tess.setLanguages(request.languages);
#else
            postToMain([]() {
                spectacle_qt_core_ocr_languages_changed(QStringList(), false);
            });
#endif
            break;
        case Request::Kind::Process:
#ifdef SPECTACLE_QT_TESSERACT
            tess.processImage(request);
#else
            postToMain([]() {
                stopTimeoutTimerOnMain();
                spectacle_qt_core_ocr_image_processed(QString(), QStringList(), false);
            });
#endif
            break;
        }
    }
}

// Ordem de destruição no exit: o Tesseract mantém singletons estáticos
// (GlobalDawgCache/ObjectCache e GlobalParams) que precisam sobreviver a
// qualquer TessBaseAPI. Se o worker OCR ainda estiver carregando modelos
// quando o processo sai, os destrutores estáticos correm em paralelo com o
// Init/End do Tesseract e provocam double-free/corrupção de heap. A solução:
// criar esses singletons na thread principal ANTES de iniciar o worker e, em
// seguida, registrar um atexit que encerra e junta o worker; por LIFO esse
// handler roda antes dos destrutores estáticos do Tesseract.
void registerOcrExitShutdown()
{
    static bool registered = false;
    if (!registered) {
        registered = true;
        std::atexit([]() { spectacle_qt_ocr_shutdown(); });
    }
}

void prepareOcrRuntimeBeforeWorker()
{
    static bool prepared = false;
    if (prepared) {
        return;
    }
    prepared = true;
#ifdef SPECTACLE_QT_TESSERACT
    tesseract::TessBaseAPI::ClearPersistentCache();
    {
        tesseract::TessBaseAPI tmp;
        tmp.SetVariable("tessedit_pageseg_mode", "3");
        tmp.End();
    }
#endif
    registerOcrExitShutdown();
}

void ensureWorker()
{
    WorkerState &state = workerState();
    std::lock_guard<std::mutex> lock(state.mutex);
    if (state.started) {
        return;
    }
    prepareOcrRuntimeBeforeWorker();
    state.stop = false;
    state.started = true;
    state.thread = std::thread(workerLoop);
}

void enqueue(Request request)
{
    ensureWorker();
    WorkerState &state = workerState();
    {
        std::lock_guard<std::mutex> lock(state.mutex);
        state.queue.push_back(std::move(request));
    }
    state.cv.notify_one();
}

} // namespace

bool spectacle_qt_ocr_engine_available()
{
#ifdef SPECTACLE_QT_TESSERACT
    return true;
#else
    return false;
#endif
}

QString spectacle_qt_ocr_datapath()
{
#ifdef SPECTACLE_QT_TESSERACT
    prepareOcrRuntimeBeforeWorker();
    tesseract::TessBaseAPI api;
    if (api.Init(nullptr, nullptr) != 0) {
        return QString();
    }
    const char *datapath = api.GetDatapath();
    const QString path = datapath ? QString::fromUtf8(datapath) : QString();
    api.End();
    return path;
#else
    return QString();
#endif
}

int spectacle_qt_ocr_timeout_ms()
{
    const int fromEnv =
        qEnvironmentVariableIntValue("SPECTACLE_QT_OCR_TIMEOUT_MS");
    return fromEnv > 0 ? fromEnv : kDefaultOcrTimeoutMs;
}

void spectacle_qt_ocr_set_timeout_override(int timeoutMs)
{
    g_timeoutOverrideMs = timeoutMs > 0 ? timeoutMs : 0;
}

void spectacle_qt_ocr_init(const QStringList &configuredLanguages)
{
    Request request;
    request.kind = Request::Kind::Init;
    request.languages = configuredLanguages;
    enqueue(std::move(request));
}

void spectacle_qt_ocr_set_languages(const QStringList &languages)
{
    Request request;
    request.kind = Request::Kind::SetLanguages;
    request.languages = languages;
    enqueue(std::move(request));
}

void spectacle_qt_ocr_process_image(const QVariant &imageVariant, const QStringList &languages)
{
    WorkerState &state = workerState();
    Request request;
    request.kind = Request::Kind::Process;
    request.languages = languages;
    request.image = imageVariant.value<QImage>();
    {
        std::lock_guard<std::mutex> lock(state.mutex);
        request.fake = state.fakeEnabled;
        request.fakeText = state.fakeText;
        request.fakeSuccess = state.fakeSuccess;
        request.fakeDelayMs = state.fakeDelayMs;
    }
    startTimeoutTimerOnMain();
    enqueue(std::move(request));
}

void spectacle_qt_ocr_shutdown()
{
    WorkerState &state = workerState();
    {
        std::lock_guard<std::mutex> lock(state.mutex);
        if (!state.started) {
            return;
        }
        state.stop = true;
    }
    state.cv.notify_all();
    if (state.thread.joinable()) {
        state.thread.join();
    }
    std::lock_guard<std::mutex> lock(state.mutex);
    state.started = false;
    state.stop = false;
    state.queue.clear();
}

QVariant spectacle_qt_ocr_language_map(const QStringList &codes, const QStringList &names)
{
    QVariantMap map;
    const qsizetype count = std::min(codes.size(), names.size());
    for (qsizetype i = 0; i < count; ++i) {
        map.insert(codes.at(i), names.at(i));
    }
    return QVariant::fromValue(map);
}

void spectacle_qt_ocr_set_fake(bool enabled,
                               const QString &text,
                               bool success,
                               int delayMs)
{
    WorkerState &state = workerState();
    std::lock_guard<std::mutex> lock(state.mutex);
    state.fakeEnabled = enabled;
    state.fakeText = text;
    state.fakeSuccess = success;
    state.fakeDelayMs = delayMs;
}

QString spectacle_qt_ocr_write_temp_text(const QString &text, const QString &timestamp)
{
    const QString path =
        QDir(QDir::tempPath()).filePath(QStringLiteral("spectacle_ocr_%1.txt").arg(timestamp));
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        return QString();
    }
    file.write(text.toUtf8());
    file.close();
    g_lastTempPath = path;
    return path;
}

namespace {
QString launchTextEditorImpl(const QString &text,
                             const QString &timestamp,
                             const QByteArray &startupId)
{
    const QString path = spectacle_qt_ocr_write_temp_text(text, timestamp);
    if (path.isEmpty()) {
        return QString();
    }
    ++g_textEditorLaunchCount;
    g_lastTextEditorText = text;
    g_lastTextEditorUrl = QUrl::fromLocalFile(path).toString();
    g_lastTextEditorStartupId = QString::fromUtf8(startupId);
    g_lastTextEditorDeleteTemp = true;
    if (!g_fakeTextEditor) {
#ifdef SPECTACLE_QT_KF6_KIO
        auto *job = new KIO::OpenUrlJob(QUrl::fromLocalFile(path));
        job->setStartupId(startupId);
        job->setDeleteTemporaryFile(true);
        job->start();
#endif
    }
    return path;
}
}

void spectacle_qt_ocr_notify_text_extracted(const QString &text,
                                            const QString &notificationText)
{
    ++g_notificationCount;
    g_lastNotificationEvent = QStringLiteral("ocrTextExtracted");
    const QString notificationTitle = spectacle_qt_i18n_text(
        QStringLiteral("@info:notification title"), QStringLiteral("Text Extracted"));
    const QString actionLabel = spectacle_qt_i18n_text(
        QStringLiteral("@action:button"), QStringLiteral("Open in Text Editor"));
    g_lastNotificationTitle = notificationTitle;
    g_lastNotificationText = notificationText;
    g_lastNotificationSourceText = text;
    g_lastNotificationHasAction = !text.isEmpty();
    g_lastNotificationActionLabel = g_lastNotificationHasAction ? actionLabel : QString();
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    g_lastNotificationAction = nullptr;
#endif
    spectacle_qt_export_hold_event_loop();

#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    if (!qEnvironmentVariableIsEmpty("DBUS_SESSION_BUS_ADDRESS")) {
        auto *notification =
            new KNotification(QStringLiteral("ocrTextExtracted"),
                              KNotification::CloseOnTimeout,
                              nullptr);
        notification->setComponentName(QStringLiteral("spectacle"));
        notification->setTitle(notificationTitle);
        notification->setText(notificationText);
        notification->setIconName(QStringLiteral("document-scan"));
        if (!text.isEmpty()) {
            auto *action = notification->addAction(actionLabel);
            g_lastNotificationAction = action;
            QPointer<KNotification> guard(notification);
            QObject::connect(action, &KNotificationAction::activated, notification,
                             [text, guard]() {
                                 const QString timestamp = QDateTime::currentDateTime().toString(
                                     QStringLiteral("yyyyMMdd_HHmmss"));
                                 const QByteArray startupId =
                                     guard ? guard->xdgActivationToken().toUtf8() : QByteArray();
                                 launchTextEditorImpl(text, timestamp, startupId);
                                 if (guard) {
                                     guard->close();
                                 }
                             });
        }
        notification->sendEvent();
    }
#endif
}

void spectacle_qt_ocr_set_fake_text_editor(bool enabled)
{
    g_fakeTextEditor = enabled;
}

QString spectacle_qt_ocr_launch_text_editor(const QString &text, const QString &timestamp)
{
    return launchTextEditorImpl(text, timestamp, QByteArray());
}

QString spectacle_qt_ocr_activate_last_text_action(const QString &timestampOverride)
{
    if (!g_lastNotificationHasAction) {
        return QString();
    }
    if (timestampOverride.isEmpty()) {
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
        if (g_lastNotificationAction) {
            QMetaObject::invokeMethod(g_lastNotificationAction.data(),
                                      "activated",
                                      Qt::DirectConnection);
            return g_lastTextEditorUrl;
        }
#endif
        const QString timestamp =
            QDateTime::currentDateTime().toString(QStringLiteral("yyyyMMdd_HHmmss"));
        return launchTextEditorImpl(g_lastNotificationSourceText, timestamp, QByteArray());
    }
    return launchTextEditorImpl(g_lastNotificationSourceText,
                                timestampOverride,
                                QByteArray());
}

int spectacle_qt_ocr_text_editor_launch_count()
{
    return g_textEditorLaunchCount;
}

QString spectacle_qt_ocr_last_text_editor_url()
{
    return g_lastTextEditorUrl;
}

QString spectacle_qt_ocr_last_text_editor_text()
{
    return g_lastTextEditorText;
}

bool spectacle_qt_ocr_last_text_editor_delete_temp()
{
    return g_lastTextEditorDeleteTemp;
}

QString spectacle_qt_ocr_last_text_editor_startup_id()
{
    return g_lastTextEditorStartupId;
}

QString spectacle_qt_ocr_last_notification_action_label()
{
    return g_lastNotificationActionLabel;
}

bool spectacle_qt_ocr_last_notification_has_action()
{
    return g_lastNotificationHasAction;
}

bool spectacle_qt_ocr_last_notification_action_live()
{
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    return !g_lastNotificationAction.isNull();
#else
    return false;
#endif
}

int spectacle_qt_ocr_notification_count()
{
    return g_notificationCount;
}

QString spectacle_qt_ocr_last_notification_event()
{
    return g_lastNotificationEvent;
}

QString spectacle_qt_ocr_last_notification_title()
{
    return g_lastNotificationTitle;
}

QString spectacle_qt_ocr_last_notification_text()
{
    return g_lastNotificationText;
}

QString spectacle_qt_ocr_last_temp_path()
{
    return g_lastTempPath;
}
