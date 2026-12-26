#include "ocr_selftest.h"

#include <QAction>
#include <QApplication>
#include <QClipboard>
#include <QColor>
#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFile>
#include <QFont>
#include <QGuiApplication>
#include <QImage>
#include <QJsonDocument>
#include <QMenu>
#include <QMetaObject>
#include <QObject>
#include <QPainter>
#include <QQuickItem>
#include <QQmlEngine>
#include <QString>
#include <QStringList>
#include <QTemporaryDir>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QVariantMap>
#include <QWidget>
#include <functional>

#include "annotation_shim.h"
#include "capture_window.h"
#include "core_factory.h"
#include "export_shim.h"
#include "ocr_shim.h"

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
#include <kquickimageeditor/annotationdocument.h>
#include <kquickimageeditor/annotationtool.h>
#endif

namespace {

void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QEventLoop loop;
        QTimer::singleShot(15, &loop, &QEventLoop::quit);
        loop.exec();
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
}

bool waitUntil(const std::function<bool()> &predicate, int maxIterations = 500)
{
    for (int i = 0; i < maxIterations; ++i) {
        if (predicate()) {
            return true;
        }
        QCoreApplication::processEvents(QEventLoop::AllEvents, 10);
        QEventLoop loop;
        QTimer::singleShot(10, &loop, &QEventLoop::quit);
        loop.exec();
    }
    return predicate();
}

int inlineCount(QObject *model)
{
    return model ? model->property("count").toInt() : -1;
}

QString inlineText(QObject *model, int row = 0)
{
    QString text;
    if (model) {
        QMetaObject::invokeMethod(model, "textAt", Qt::DirectConnection,
                                  Q_RETURN_ARG(QString, text), Q_ARG(int, row));
    }
    return text;
}

int inlineInt(QObject *model, const char *method, int row = 0)
{
    int value = -1;
    if (model) {
        QMetaObject::invokeMethod(model, method, Qt::DirectConnection,
                                  Q_RETURN_ARG(int, value), Q_ARG(int, row));
    }
    return value;
}

QString inlineSummary(QObject *model)
{
    return QStringLiteral("count=%1 text=%2 type=%3 subtype=%4 controls=%5 behaviors=%6")
        .arg(inlineCount(model))
        .arg(inlineText(model))
        .arg(inlineInt(model, "typeAt"))
        .arg(inlineInt(model, "subtypeAt"))
        .arg(inlineInt(model, "controlsAt"))
        .arg(inlineInt(model, "behaviorsAt"));
}

void collectQmlObjects(QObject *root, QList<QObject *> &out)
{
    for (QObject *child : root->findChildren<QObject *>()) {
        if (!out.contains(child)) {
            out.append(child);
        }
    }
    if (auto *item = qobject_cast<QQuickItem *>(root)) {
        const std::function<void(QQuickItem *)> walk = [&](QQuickItem *it) {
            for (QQuickItem *childItem : it->childItems()) {
                if (!out.contains(childItem)) {
                    out.append(childItem);
                }
                walk(childItem);
            }
        };
        walk(item);
    }
}

QList<QObject *> allQmlObjects(QObject *root)
{
    QList<QObject *> out;
    collectQmlObjects(root, out);
    return out;
}

QObject *findButtonWithText(QObject *root, const QString &text)
{
    for (QObject *object : allQmlObjects(root)) {
        const QMetaObject *mo = object->metaObject();
        if (mo->indexOfProperty("text") < 0 || mo->indexOfProperty("enabled") < 0
            || mo->indexOfProperty("visible") < 0) {
            continue;
        }
        if (object->property("text").toString() == text) {
            return object;
        }
    }
    return nullptr;
}

QImage currentManagerImage(QObject *manager)
{
    QVariant image;
    QMetaObject::invokeMethod(manager, "currentImage", Qt::DirectConnection,
                              Q_RETURN_ARG(QVariant, image));
    return image.value<QImage>();
}

QMenu *findSpectacleMenu(QObject *owner)
{
    const QString needle = QStringLiteral("spectacleQtMenu:")
        + QString::fromLatin1(owner->metaObject()->className());
    for (QWidget *widget : QApplication::allWidgets()) {
        if (auto *menu = qobject_cast<QMenu *>(widget)) {
            if (menu->objectName() == needle) {
                return menu;
            }
        }
    }
    return nullptr;
}

QAction *findOcrSubmenuAction(QMenu *menu)
{
    if (!menu) {
        return nullptr;
    }
    for (QAction *action : menu->actions()) {
        if (action->menu() && action->text() == QStringLiteral("Extract Text by Language")) {
            return action;
        }
    }
    return nullptr;
}

void clearInline(QObject *model)
{
    if (model) {
        QMetaObject::invokeMethod(model, "clear", Qt::DirectConnection);
    }
}

QString makeTextImage(const QString &path)
{
    QImage image(640, 220, QImage::Format_RGB32);
    image.fill(Qt::white);
    {
        QPainter painter(&image);
        QFont font = painter.font();
        font.setPixelSize(72);
        font.setBold(true);
        painter.setFont(font);
        painter.setPen(Qt::black);
        painter.drawText(QRect(0, 0, 640, 220), Qt::AlignCenter, QStringLiteral("HELLO WORLD"));
        painter.end();
    }
    image.save(path, "PNG");
    return path;
}

QString makePlainImage(const QString &path)
{
    QImage image(200, 120, QImage::Format_ARGB32_Premultiplied);
    image.fill(QColor(40, 90, 140));
    image.save(path, "PNG");
    return path;
}

} // namespace

int spectacle_qt_ocr_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "OCR_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "OCR_TEST FAIL" << name << "detail=" << detail;
        }
    };

    CaptureWindow viewer;
    viewer.resize(900, 700);
    const bool loaded = viewer.loadViewer();
    viewer.show();
    pump(6);
    QQmlEngine *engine = viewer.engine();
    QObject *core = engine ? engine->singletonInstance<QObject *>(
                                 QStringLiteral("org.kde.spectacle.private"),
                                 QStringLiteral("SpectacleCore"))
                           : nullptr;
    QObject *manager = engine ? engine->singletonInstance<QObject *>(
                                    QStringLiteral("org.kde.spectacle.private"),
                                    QStringLiteral("ExportManager"))
                              : nullptr;
    QObject *inlineModel = engine ? engine->singletonInstance<QObject *>(
                                        QStringLiteral("org.kde.spectacle.private"),
                                        QStringLiteral("InlineMessageModel"))
                                  : nullptr;
    check("viewer_and_singletons", loaded && core && manager && inlineModel);
    if (!loaded || !core || !manager || !inlineModel) {
        qInfo().noquote() << "OCR_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    check("tesseract_engine_compiled", spectacle_qt_ocr_engine_available());
    const QString datapath = spectacle_qt_ocr_datapath();
    check("tesseract_datapath_available",
          !datapath.isEmpty() && QFile::exists(datapath + QStringLiteral("/afr.traineddata")),
          datapath);

    // Inicialização assíncrona: aguarda ocrAvailable/ocrStatus.
    const bool ready = waitUntil([&] {
        return core->property("ocrAvailable").toBool()
            && core->property("ocrStatus").toInt() == 0;
    }, 600);
    check("ocr_initializes_ready",
          ready && core->property("ocrAvailable").toBool()
              && core->property("ocrStatus").toInt() == 0,
          QStringLiteral("available=%1 status=%2")
              .arg(core->property("ocrAvailable").toString())
              .arg(core->property("ocrStatus").toInt()));

    QString currentCode;
    QMetaObject::invokeMethod(core, "ocrCurrentLanguageCode", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, currentCode));
    QVariant languagesVariant;
    QMetaObject::invokeMethod(core, "ocrAvailableLanguages", Qt::DirectConnection,
                              Q_RETURN_ARG(QVariant, languagesVariant));
    const QVariantMap languageMap = languagesVariant.toMap();
    check("ocr_language_catalog_fallback",
          languageMap.contains(QStringLiteral("afr"))
              && !languageMap.contains(QStringLiteral("osd"))
              && !languageMap.value(QStringLiteral("afr")).toString().isEmpty()
              && currentCode == QStringLiteral("afr"),
          QStringLiteral("current=%1 map=%2").arg(currentCode)
              .arg(QString::fromUtf8(QJsonDocument::fromVariant(languageMap).toJson())));
    const QString afrName = languageMap.value(QStringLiteral("afr")).toString();

    // O fallback (eng configurado -> afr disponível) deve ser persistido no
    // spectaclerc, como em OcrManager::handleInitializationComplete.
    const QString configPath = qEnvironmentVariable("SPECTACLE_CONFIG");
    if (!configPath.isEmpty()) {
        QFile configFile(configPath);
        const bool opened = configFile.open(QIODevice::ReadOnly);
        const QString configText = opened ? QString::fromUtf8(configFile.readAll()) : QString();
        const bool persisted = configText.contains(QStringLiteral("ocrLanguages=afr"));
        // Só exige persistência quando o fallback foi de fato usado (eng não
        // está instalado neste ambiente).
        check("ocr_fallback_persisted_in_config",
              currentCode == QStringLiteral("afr") ? persisted : true,
              configText.left(300));
    }

    // OCR-20: botão "Extract Text" visível/habilitado no Viewer quando OCR
    // disponível; desabilitado em Processing; oculto/desabilitado em vídeo.
    QQuickItem *viewerRoot = viewer.overlayRoot();
    pump(4);
    QObject *extractButton =
        findButtonWithText(viewerRoot, QStringLiteral("Extract Text"));
    check("ocr_action_button_visible_in_viewer",
          extractButton && extractButton->property("visible").toBool()
              && extractButton->property("enabled").toBool(),
          extractButton ? QStringLiteral("visible=%1 enabled=%2")
                              .arg(extractButton->property("visible").toString())
                              .arg(extractButton->property("enabled").toString())
                        : QStringLiteral("missing"));

    QTemporaryDir tempDir;
    const QString textImage = makeTextImage(tempDir.filePath(QStringLiteral("text.png")));
    const QString plainImage = makePlainImage(tempDir.filePath(QStringLiteral("plain.png")));

    auto expireNotifications = [&](int count) {
        for (int i = 0; i < count; ++i) {
            QMetaObject::invokeMethod(core, "ocrNotificationExpired", Qt::DirectConnection);
        }
        if (count > 0) {
            waitUntil([&] { return !spectacle_qt_export_event_loop_held(); }, 80);
        }
    };

    // ---------------- OCR-19: ExportMenu > Extract Text by Language ----------------
    QObject *exportMenu = engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ExportMenu"));
    auto setFake = [&](bool enabled, const QString &text, bool success, int delayMs) {
        QMetaObject::invokeMethod(core, "setFakeOcr", Qt::DirectConnection,
                                  Q_ARG(bool, enabled), Q_ARG(QString, text),
                                  Q_ARG(bool, success), Q_ARG(int, delayMs));
    };
    auto openExportMenu = [&]() -> QMenu * {
        if (!exportMenu || !viewerRoot) {
            return nullptr;
        }
        QMetaObject::invokeMethod(exportMenu, "popup", Q_ARG(QObject *, viewerRoot));
        pump(4);
        return findSpectacleMenu(exportMenu);
    };
    auto closeExportMenu = [&]() {
        if (exportMenu) {
            exportMenu->setProperty("visible", false);
        }
        pump(2);
    };

    {
        QMenu *menu = openExportMenu();
        QAction *submenuAction = findOcrSubmenuAction(menu);
        QMenu *submenu = submenuAction ? submenuAction->menu() : nullptr;
        QStringList actionTexts;
        bool allEnabled = submenu != nullptr && !submenu->actions().isEmpty();
        if (submenu) {
            for (QAction *action : submenu->actions()) {
                actionTexts.append(action->text());
                allEnabled = allEnabled && action->isEnabled();
            }
        }
        check("export_menu_ocr_submenu_ready",
              menu && submenuAction && submenu && submenuAction->isEnabled()
                  && submenu->actions().size() >= 1
                  && actionTexts.contains(afrName)
                  && !actionTexts.contains(QStringLiteral("Orientation and Script Detection"))
                  && !actionTexts.contains(QStringLiteral("OCR engine is initializing…"))
                  && !actionTexts.contains(QStringLiteral("OCR is not available. Please install Tesseract OCR."))
                  && allEnabled,
              QStringLiteral("action=%1 submenu=%2 enabled=%3 icon=%4 texts=[%5]")
                  .arg(submenuAction != nullptr).arg(submenu != nullptr)
                  .arg(submenuAction ? submenuAction->isEnabled() : false)
                  .arg(submenuAction ? submenuAction->icon().name() : QString())
                  .arg(actionTexts.join(QStringLiteral("|"))));

        // Disparar a ação do idioma deve chamar
        // startOcrExtractionWithLanguage(code) e concluir o OCR fake.
        setFake(true, QStringLiteral("menu language ocr"), true, 0);
        clearInline(inlineModel);
        spectacle_qt_export_clipboard_set_text(QString());
        const int notificationsBeforeMenu = spectacle_qt_ocr_notification_count();
        QAction *languageAction = nullptr;
        if (submenu) {
            for (QAction *action : submenu->actions()) {
                if (action->text() == afrName) {
                    languageAction = action;
                    break;
                }
            }
        }
        if (languageAction) {
            languageAction->trigger();
        }
        const bool menuOcrDone = waitUntil([&] {
            return core->property("ocrStatus").toInt() == 0
                && QGuiApplication::clipboard()->text() == QStringLiteral("menu language ocr")
                && spectacle_qt_ocr_notification_count() > notificationsBeforeMenu;
        }, 200);
        check("export_menu_ocr_language_triggers_extraction",
              languageAction && menuOcrDone
                  && inlineText(inlineModel) == QStringLiteral("Text extraction completed"),
              QStringLiteral("action=%1 done=%2 clip=[%3] inline=[%4]")
                  .arg(languageAction != nullptr).arg(menuOcrDone)
                  .arg(QGuiApplication::clipboard()->text())
                  .arg(inlineSummary(inlineModel)));
        expireNotifications(1);
        closeExportMenu();
        setFake(false, QString(), true, 0);
    }

    // ---------------- OCR real (Tesseract) ----------------
    bool captureOk = false;
    QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, textImage));
    clearInline(inlineModel);
    const int notificationsBeforeReal = spectacle_qt_ocr_notification_count();
    spectacle_qt_export_clipboard_set_text(QStringLiteral("initial"));
    bool started = false;
    QMetaObject::invokeMethod(core, "startOcrExtraction", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, started));
    check("ocr_real_started", captureOk && started,
          QStringLiteral("capture=%1 started=%2 status=%3")
              .arg(captureOk).arg(started).arg(core->property("ocrStatus").toInt()));

    const bool realDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() != 1
            && spectacle_qt_ocr_notification_count() > notificationsBeforeReal;
    }, 800);
    const QString recognized = QGuiApplication::clipboard()->text();
    const QString realNotification = spectacle_qt_ocr_last_notification_text();
    const QString expectedRealText =
        QStringLiteral("Text copied to clipboard.\nLanguages used: %1").arg(afrName);
    check("ocr_real_completes_and_copies_text",
          realDone && core->property("ocrStatus").toInt() == 0
              && inlineCount(inlineModel) == 1
              && inlineText(inlineModel) == QStringLiteral("Text extraction completed")
              && inlineInt(inlineModel, "typeAt") == 1
              && inlineInt(inlineModel, "subtypeAt") == 5
              && inlineInt(inlineModel, "behaviorsAt") == 1
              && !recognized.trimmed().isEmpty(),
          QStringLiteral("status=%1 inline=[%2] clip=[%3]")
              .arg(core->property("ocrStatus").toInt())
              .arg(inlineSummary(inlineModel), recognized));
    qInfo().noquote() << "OCR_RECOGNIZED_TEXT" << recognized;
    check("ocr_real_recognizes_hello_world",
          recognized.contains(QStringLiteral("HELLO"), Qt::CaseInsensitive)
              && recognized.contains(QStringLiteral("WORLD"), Qt::CaseInsensitive),
          recognized);
    check("ocr_real_notification_payload",
          spectacle_qt_ocr_notification_count() == notificationsBeforeReal + 1
              && spectacle_qt_ocr_last_notification_event() == QStringLiteral("ocrTextExtracted")
              && spectacle_qt_ocr_last_notification_title() == QStringLiteral("Text Extracted")
              && realNotification == expectedRealText
              && spectacle_qt_export_event_loop_held(),
          QStringLiteral("count=%1 event=%2 title=%3 text=[%4] expected=[%5] held=%6")
              .arg(spectacle_qt_ocr_notification_count())
              .arg(spectacle_qt_ocr_last_notification_event())
              .arg(spectacle_qt_ocr_last_notification_title())
              .arg(realNotification, expectedRealText)
              .arg(spectacle_qt_export_event_loop_held()));
    pump(2);
    check("ocr_action_enabled_after_completion",
          extractButton && extractButton->property("enabled").toBool(),
          extractButton ? extractButton->property("enabled").toString()
                        : QStringLiteral("missing"));

    // "Open in Text Editor": arquivo temporário spectacle_ocr_<timestamp>.txt.
    const QString tempText = QStringLiteral("linha 1\nlinha 2");
    const QString tempPath =
        spectacle_qt_ocr_write_temp_text(tempText, QStringLiteral("20260102_030405"));
    QFile tempFile(tempPath);
    const bool tempOk = tempPath.endsWith(QStringLiteral("/spectacle_ocr_20260102_030405.txt"))
        && tempFile.open(QIODevice::ReadOnly)
        && QString::fromUtf8(tempFile.readAll()) == tempText;
    tempFile.close();
    QFile::remove(tempPath);
    check("ocr_temp_text_file_written", tempOk, tempPath);
    expireNotifications(1);
    check("ocr_notification_keepalive_released",
          !spectacle_qt_export_event_loop_held(), QStringLiteral("held=1"));

    // ---------------- OCR fake determinístico ----------------
    auto startDefault = [&]() {
        bool ok = false;
        QMetaObject::invokeMethod(core, "startOcrExtraction", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, ok));
        return ok;
    };
    auto startWithLanguage = [&](const QString &language) {
        bool ok = false;
        QMetaObject::invokeMethod(core, "startOcrExtractionWithLanguage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, ok), Q_ARG(QString, language));
        return ok;
    };

    // 1. Sucesso fake.
    QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, plainImage));
    setFake(true, QStringLiteral("hello from ocr"), true, 0);
    clearInline(inlineModel);
    spectacle_qt_export_clipboard_set_text(QStringLiteral("previous"));
    const int notificationsBeforeFake = spectacle_qt_ocr_notification_count();
    const bool fakeStarted = startDefault();
    const bool fakeDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 0
            && spectacle_qt_ocr_notification_count() > notificationsBeforeFake;
    }, 200);
    check("ocr_fake_success_flow",
          captureOk && fakeStarted && fakeDone
              && QGuiApplication::clipboard()->text() == QStringLiteral("hello from ocr")
              && inlineText(inlineModel) == QStringLiteral("Text extraction completed")
              && inlineInt(inlineModel, "typeAt") == 1
              && spectacle_qt_ocr_notification_count() == notificationsBeforeFake + 1
              && spectacle_qt_ocr_last_notification_text().contains(afrName),
          QStringLiteral("clip=[%1] inline=[%2] notify=[%3]")
              .arg(QGuiApplication::clipboard()->text())
              .arg(inlineSummary(inlineModel), spectacle_qt_ocr_last_notification_text()));
    expireNotifications(1);

    // 2. Sucesso sem texto: "No text found in the image", sem copiar/notificar.
    setFake(true, QString(), true, 0);
    clearInline(inlineModel);
    spectacle_qt_export_clipboard_set_text(QStringLiteral("keep"));
    const int notificationsBeforeEmpty = spectacle_qt_ocr_notification_count();
    const bool emptyStarted = startDefault();
    const bool emptyDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 0
            && inlineText(inlineModel) == QStringLiteral("No text found in the image");
    }, 200);
    check("ocr_fake_empty_text_flow",
          emptyStarted && emptyDone
              && QGuiApplication::clipboard()->text() == QStringLiteral("keep")
              && inlineInt(inlineModel, "typeAt") == 0
              && inlineInt(inlineModel, "subtypeAt") == 5
              && spectacle_qt_ocr_notification_count() == notificationsBeforeEmpty,
          inlineSummary(inlineModel));

    // 3. Falha: "Text extraction failed", status Error; depois recupera.
    setFake(true, QString(), false, 0);
    clearInline(inlineModel);
    const bool failStarted = startDefault();
    const bool failDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 2
            && inlineText(inlineModel) == QStringLiteral("Text extraction failed");
    }, 200);
    check("ocr_fake_failure_flow",
          failStarted && failDone
              && inlineInt(inlineModel, "typeAt") == 2
              && inlineInt(inlineModel, "subtypeAt") == 5
              && spectacle_qt_ocr_notification_count() == notificationsBeforeEmpty,
          inlineSummary(inlineModel));

    setFake(true, QStringLiteral("recovered"), true, 0);
    clearInline(inlineModel);
    const bool recoverStarted = startDefault();
    const bool recoverDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 0
            && QGuiApplication::clipboard()->text() == QStringLiteral("recovered");
    }, 200);
    check("ocr_recovers_after_failure",
          recoverStarted && recoverDone
              && inlineText(inlineModel) == QStringLiteral("Text extraction completed"),
          inlineSummary(inlineModel));
    expireNotifications(1);

    // 4. Idioma avulso: não persiste e restaura os idiomas configurados.
    setFake(true, QStringLiteral("one off"), true, 0);
    clearInline(inlineModel);
    spectacle_qt_export_clipboard_set_text(QString());
    const int notificationsBeforeOneOff = spectacle_qt_ocr_notification_count();
    const bool oneOffStarted = startWithLanguage(QStringLiteral("eng"));
    const bool oneOffDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 0
            && QGuiApplication::clipboard()->text() == QStringLiteral("one off")
            && spectacle_qt_ocr_notification_count() > notificationsBeforeOneOff;
    }, 200);
    pump(4);
    QString codeAfterOneOff;
    QMetaObject::invokeMethod(core, "ocrCurrentLanguageCode", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, codeAfterOneOff));
    check("ocr_one_off_language_restores_configured",
          oneOffStarted && oneOffDone
              && codeAfterOneOff == QStringLiteral("afr")
              && spectacle_qt_ocr_notification_count() == notificationsBeforeOneOff + 1,
          QStringLiteral("started=%1 done=%2 code=%3").arg(oneOffStarted).arg(oneOffDone)
              .arg(codeAfterOneOff));
    expireNotifications(1);

    // 5. Requisição concorrente: durante Processing o botão/ação fica
    // desabilitado e a segunda requisição é rejeitada com failed.
    setFake(true, QStringLiteral("slow ok"), true, 400);
    clearInline(inlineModel);
    const int notificationsBeforeConcurrent = spectacle_qt_ocr_notification_count();
    const bool firstStarted = startDefault();
    check("ocr_starts_processing_and_disables_action",
          firstStarted && core->property("ocrStatus").toInt() == 1
              && inlineCount(inlineModel) == 1
              && inlineText(inlineModel) == QStringLiteral("Extracting text from image...")
              && inlineInt(inlineModel, "typeAt") == 0
              && inlineInt(inlineModel, "subtypeAt") == 5
              && inlineInt(inlineModel, "controlsAt") == 4
              && inlineInt(inlineModel, "behaviorsAt") == 2
              && extractButton && !extractButton->property("enabled").toBool(),
          inlineSummary(inlineModel));
    {
        // OCR-19: durante Processing o submenu e TODAS as ações de idioma
        // ficam desabilitados.
        if (exportMenu && viewerRoot) {
            QMetaObject::invokeMethod(exportMenu, "popup", Q_ARG(QObject *, viewerRoot));
            pump(1);
        }
        QMenu *menu = findSpectacleMenu(exportMenu);
        QAction *submenuAction = findOcrSubmenuAction(menu);
        QMenu *submenu = submenuAction ? submenuAction->menu() : nullptr;
        bool allDisabled = submenu != nullptr && !submenu->actions().isEmpty();
        if (submenu) {
            for (QAction *action : submenu->actions()) {
                allDisabled = allDisabled && !action->isEnabled();
            }
        }
        check("export_menu_ocr_submenu_disabled_while_processing",
              submenuAction && !submenuAction->isEnabled() && submenu
                  && !submenu->isEnabled() && allDisabled,
              QStringLiteral("action=%1 actionEnabled=%2 submenuEnabled=%3 submenu=%4")
                  .arg(submenuAction != nullptr)
                  .arg(submenuAction ? submenuAction->isEnabled() : false)
                  .arg(submenu ? submenu->isEnabled() : false)
                  .arg(submenu != nullptr));
        closeExportMenu();
    }
    const bool secondStarted = startDefault();
    check("ocr_rejects_while_processing",
          firstStarted && !secondStarted
              && core->property("ocrStatus").toInt() == 1
              && inlineText(inlineModel) == QStringLiteral("Text extraction failed"),
          QStringLiteral("first=%1 second=%2 status=%3 inline=[%4]")
              .arg(firstStarted).arg(secondStarted)
              .arg(core->property("ocrStatus").toInt())
              .arg(inlineSummary(inlineModel)));
    const bool concurrentDone = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 0
            && QGuiApplication::clipboard()->text() == QStringLiteral("slow ok")
            && spectacle_qt_ocr_notification_count() > notificationsBeforeConcurrent;
    }, 300);
    check("ocr_processing_completes_after_rejected_second",
          concurrentDone
              && inlineText(inlineModel) == QStringLiteral("Text extraction completed"),
          inlineSummary(inlineModel));
    expireNotifications(1);

    // 6. Timeout: status Error + "Text extraction failed"; worker tardio ainda
    // chama handleRecognitionComplete (como no C++).
    spectacle_qt_ocr_set_timeout_override(80);
    setFake(true, QStringLiteral("late result"), true, 260);
    clearInline(inlineModel);
    const int notificationsBeforeTimeout = spectacle_qt_ocr_notification_count();
    const bool timeoutStarted = startDefault();
    const bool timedOut = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 2
            && inlineText(inlineModel) == QStringLiteral("Text extraction failed");
    }, 80);
    check("ocr_timeout_marks_error",
          timeoutStarted && timedOut
              && inlineInt(inlineModel, "typeAt") == 2
              && inlineInt(inlineModel, "subtypeAt") == 5,
          QStringLiteral("status=%1 inline=[%2]")
              .arg(core->property("ocrStatus").toInt())
              .arg(inlineSummary(inlineModel)));
    const bool lateCompleted = waitUntil([&] {
        return core->property("ocrStatus").toInt() == 0
            && QGuiApplication::clipboard()->text() == QStringLiteral("late result")
            && spectacle_qt_ocr_notification_count() > notificationsBeforeTimeout;
    }, 400);
    check("ocr_late_worker_result_after_timeout",
          lateCompleted
              && inlineText(inlineModel) == QStringLiteral("Text extraction completed"),
          inlineSummary(inlineModel));
    spectacle_qt_ocr_set_timeout_override(0);
    expireNotifications(1);

    // 7. Sem screenshot: "No screenshot available." (status continua Ready).
    QMetaObject::invokeMethod(manager, "clearImage", Qt::DirectConnection);
    clearInline(inlineModel);
    const bool noShotStarted = startDefault();
    check("ocr_no_screenshot_message",
          !noShotStarted && core->property("ocrStatus").toInt() == 0
              && inlineCount(inlineModel) == 1
              && inlineText(inlineModel) == QStringLiteral("No screenshot available.")
              && inlineInt(inlineModel, "typeAt") == 2
              && inlineInt(inlineModel, "subtypeAt") == 5,
          inlineSummary(inlineModel));
    QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, plainImage));

    // 9. Engine indisponível: "OCR is not available." (feito antes do teste de
    // vídeo para o botão ainda estar disponível).
    // OCR-20: botão oculto/desabilitado em videoMode.
    QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, plainImage));
    clearInline(inlineModel);
    core->setProperty("videoMode", true);
    pump(2);
    check("ocr_action_hidden_in_video_mode_viewer",
          extractButton && !extractButton->property("visible").toBool()
              && !extractButton->property("enabled").toBool(),
          extractButton ? QStringLiteral("visible=%1 enabled=%2")
                              .arg(extractButton->property("visible").toString())
                              .arg(extractButton->property("enabled").toString())
                        : QStringLiteral("missing"));
    const bool videoStarted = startDefault();
    core->setProperty("videoMode", false);
    pump(2);
    check("ocr_disabled_in_video_mode",
          !videoStarted && inlineCount(inlineModel) == 0,
          inlineSummary(inlineModel));

    // OCR-20: botão Extract Text também presente no overlay quando disponível.
    {
        CaptureWindow overlay;
        const bool overlayLoaded = overlay.loadOverlay();
        overlay.show();
        pump(6);
        QObject *overlayExtract = overlayLoaded
            ? findButtonWithText(overlay.overlayRoot(), QStringLiteral("Extract Text"))
            : nullptr;
        check("ocr_action_button_visible_in_overlay",
              overlayLoaded && overlayExtract
                  && overlayExtract->property("visible").toBool()
                  && overlayExtract->property("enabled").toBool(),
              overlayExtract ? QStringLiteral("visible=%1 enabled=%2")
                                   .arg(overlayExtract->property("visible").toString())
                                   .arg(overlayExtract->property("enabled").toString())
                             : QStringLiteral("missing"));
        overlay.close();
        pump(2);
    }

    // ---------------- OCR-28: OCR usa a imagem anotada (syncExportImage) ----------------
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    {
        QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, textImage));
        pump(1);
        auto *document = qobject_cast<AnnotationDocument *>(
            spectacle_qt_annotation_document_variant().value<QObject *>());
        const bool hasDocument = document != nullptr;
        if (document) {
            document->tool()->setType(AnnotationTool::FreehandTool);
            document->tool()->setStrokeWidth(18);
            document->tool()->setStrokeColor(QColor(255, 0, 0, 255));
            document->beginItem(QPointF(40, 110));
            document->continueItem(QPointF(200, 110));
            document->continueItem(QPointF(360, 110));
            document->finishItem();
        }
        pump(1);
        const bool timerBefore = spectacle_qt_annotation_timer_active();
        const int syncBefore = spectacle_qt_annotation_sync_count();
        setFake(true, QStringLiteral("synced annotation"), true, 150);
        clearInline(inlineModel);
        const bool annotatedStarted = startDefault();
        const int syncAfterStart = spectacle_qt_annotation_sync_count();
        const bool timerAfterStart = spectacle_qt_annotation_timer_active();
        const QImage exported = currentManagerImage(manager);
        const QImage base(textImage);
        const QColor exportedPixel = exported.isNull() ? QColor()
                                                       : QColor(exported.pixel(120, 110));
        const QColor basePixel = QColor(base.pixel(120, 110));
        const bool pixelAnnotated = exportedPixel.isValid()
            && exportedPixel.red() > 180 && exportedPixel.green() < 80
            && exportedPixel.blue() < 80
            && basePixel.red() > 200 && basePixel.green() > 200 && basePixel.blue() > 200;
        const int notificationsBeforeAnnotated = spectacle_qt_ocr_notification_count();
        const bool annotatedDone = waitUntil([&] {
            return core->property("ocrStatus").toInt() == 0
                && spectacle_qt_ocr_notification_count() > notificationsBeforeAnnotated;
        }, 200);
        check("ocr_syncs_annotated_image_before_recognition",
              hasDocument && annotatedStarted && timerBefore && !timerAfterStart
                  && syncAfterStart == syncBefore + 1 && pixelAnnotated,
              QStringLiteral("doc=%1 started=%2 timer=%3->%4 syncs=%5->%6 pixel=%7 base=%8")
                  .arg(hasDocument).arg(annotatedStarted)
                  .arg(timerBefore).arg(timerAfterStart)
                  .arg(syncBefore).arg(syncAfterStart)
                  .arg(exportedPixel.name(), basePixel.name()));
        check("ocr_annotated_flow_completes",
              annotatedDone
                  && QGuiApplication::clipboard()->text() == QStringLiteral("synced annotation"),
              inlineSummary(inlineModel));
        expireNotifications(1);
    }
#else
    check("ocr_syncs_annotated_image_before_recognition", false,
          QStringLiteral("KQuickImageEditor indisponivel"));
#endif

    // 10. Engine indisponível: "OCR is not available." e mensagem no submenu
    // Export > Extract Text by Language.
    QMetaObject::invokeMethod(core, "ocrInitFinished", Qt::DirectConnection,
                              Q_ARG(bool, false), Q_ARG(QStringList, QStringList()),
                              Q_ARG(QStringList, QStringList()));
    {
        QMenu *menu = openExportMenu();
        QAction *submenuAction = findOcrSubmenuAction(menu);
        QMenu *submenu = submenuAction ? submenuAction->menu() : nullptr;
        QStringList actionTexts;
        bool allDisabled = submenu != nullptr && submenu->actions().size() == 1;
        if (submenu) {
            for (QAction *action : submenu->actions()) {
                actionTexts.append(action->text());
                allDisabled = allDisabled && !action->isEnabled();
            }
        }
        check("export_menu_ocr_submenu_unavailable_message",
              submenuAction && !submenuAction->isEnabled() && submenu
                  && !submenu->isEnabled() && allDisabled
                  && actionTexts.size() == 1
                  && actionTexts.first()
                      == QStringLiteral("OCR is not available. Please install Tesseract OCR."),
              QStringLiteral("action=%1 enabled=%2 texts=[%3]")
                  .arg(submenuAction != nullptr)
                  .arg(submenuAction ? submenuAction->isEnabled() : false)
                  .arg(actionTexts.join(QStringLiteral("|"))));
        closeExportMenu();
    }
    clearInline(inlineModel);
    const bool unavailableStarted = startDefault();
    check("ocr_unavailable_message",
          !unavailableStarted
              && !core->property("ocrAvailable").toBool()
              && core->property("ocrStatus").toInt() == 2
              && inlineCount(inlineModel) == 1
              && inlineText(inlineModel) == QStringLiteral("OCR is not available.")
              && inlineInt(inlineModel, "typeAt") == 2
              && inlineInt(inlineModel, "subtypeAt") == 5,
          inlineSummary(inlineModel));

    spectacle_qt_ocr_shutdown();
    viewer.close();
    pump(2);
    qInfo().noquote() << "OCR_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
