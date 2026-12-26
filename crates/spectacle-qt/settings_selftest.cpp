#include "settings_selftest.h"

#include <QAction>
#include <QApplication>
#include <QCoreApplication>
#include <QDebug>
#include <QEventLoop>
#include <QGuiApplication>
#include <QMenu>
#include <QMessageBox>
#include <QMetaObject>
#include <QObject>
#include <QQuickItem>
#include <QQuickView>
#include <QScreen>
#include <QQmlEngine>
#include <QStringList>
#include <QVariant>
#include <QWidget>

#include "capture_window.h"
#include "core_factory.h"

namespace {
void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 10);
    }
}

void collectObjects(QObject *object, QList<QObject *> &out)
{
    if (!object) {
        return;
    }
    out.append(object);
    for (QObject *child : object->children()) {
        collectObjects(child, out);
    }
    if (auto *item = qobject_cast<QQuickItem *>(object)) {
        for (QQuickItem *child : item->childItems()) {
            collectObjects(child, out);
        }
    }
}

QObject *findByName(QObject *root, const QString &name)
{
    if (!root) {
        return nullptr;
    }
    QList<QObject *> objects;
    collectObjects(root, objects);
    for (QObject *object : objects) {
        if (object->objectName() == name) {
            return object;
        }
    }
    return nullptr;
}

bool clickByName(QObject *root, const QString &name)
{
    QObject *object = findByName(root, name);
    if (!object) {
        return false;
    }
    if (object->metaObject()->indexOfMethod("clicked()") >= 0) {
        return QMetaObject::invokeMethod(object, "clicked", Qt::DirectConnection);
    }
    return QMetaObject::invokeMethod(object, "click", Qt::DirectConnection);
}

QObject *findByText(QObject *root, const QString &text)
{
    QList<QObject *> objects;
    collectObjects(root, objects);
    for (QObject *object : objects) {
        if (object->metaObject()->indexOfProperty("text") >= 0
            && object->property("text").toString() == text) {
            return object;
        }
    }
    return nullptr;
}

QQuickView *findPreferencesView()
{
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        auto *view = qobject_cast<QQuickView *>(window);
        if (view && view->rootObject()
            && view->rootObject()->objectName() == QStringLiteral("ocrPreferencesDialog")) {
            return view;
        }
    }
    return nullptr;
}

QQuickView *openPreferences()
{
    spectacle_qt_show_preferences_dialog();
    for (int i = 0; i < 200; ++i) {
        pump(1);
        if (auto *view = findPreferencesView()) {
            pump(4);
            return view;
        }
    }
    return nullptr;
}

QObject *singleton(QQmlEngine *engine, const char *name)
{
    return engine->singletonInstance<QObject *>(QStringLiteral("org.kde.spectacle.private"),
                                                QString::fromLatin1(name));
}

QMenu *findQMenuContaining(const QString &text)
{
    for (QWidget *widget : QApplication::allWidgets()) {
        auto *menu = qobject_cast<QMenu *>(widget);
        if (!menu) {
            continue;
        }
        for (QAction *action : menu->actions()) {
            if (action->text() == text) {
                return menu;
            }
        }
    }
    return nullptr;
}

QAction *findMenuAction(QMenu *menu, const QString &text)
{
    if (!menu) {
        return nullptr;
    }
    for (QAction *action : menu->actions()) {
        if (action->text() == text) {
            return action;
        }
    }
    return nullptr;
}
} // namespace

int spectacle_qt_settings_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "SETTINGS_DIALOG_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "SETTINGS_DIALOG_TEST FAIL" << name << "detail=" << detail;
        }
    };

    // 1. Estrutura do SettingsDialog (4 páginas + botões + OCR compat).
    QQuickView *view = openPreferences();
    check("settings_dialog_opens", view != nullptr);
    if (!view) {
        qInfo().noquote() << "SETTINGS_DIALOG_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    QObject *root = view->rootObject();
    QQmlEngine *engine = view->engine();
    QObject *settings = singleton(engine, "Settings");
    QObject *shortcuts = singleton(engine, "ShortcutsEditor");
    QObject *ocrPrefs = singleton(engine, "OcrPreferences");
    check("settings_singletons",
          settings && shortcuts && ocrPrefs,
          QStringLiteral("settings=%1 shortcuts=%2 ocr=%3")
              .arg(settings != nullptr).arg(shortcuts != nullptr).arg(ocrPrefs != nullptr));
    const QStringList pageNames = root->property("pageNames").toStringList();
    check("settings_dialog_four_pages",
          pageNames == QStringList{QStringLiteral("General"), QStringLiteral("Image Saving"),
                                   QStringLiteral("Video Saving"), QStringLiteral("Shortcuts")}
              && findByName(root, QStringLiteral("settingsPageList")) != nullptr,
          pageNames.join(QStringLiteral("|")));
    QObject *defaultsButton = findByName(root, QStringLiteral("ocrDefaultsButton"));
    QObject *cancelButton = findByName(root, QStringLiteral("ocrCancelButton"));
    QObject *applyButton = findByName(root, QStringLiteral("ocrApplyButton"));
    QObject *okButton = findByName(root, QStringLiteral("ocrOkButton"));
    QObject *helpButton = findByName(root, QStringLiteral("settingsHelpButton"));
    check("settings_dialog_buttons",
          defaultsButton && cancelButton && applyButton && okButton && helpButton
              && !applyButton->property("enabled").toBool(),
          QStringLiteral("defaults=%1 cancel=%2 apply=%3 ok=%4 help=%5")
              .arg(defaultsButton != nullptr).arg(cancelButton != nullptr)
              .arg(applyButton != nullptr).arg(okButton != nullptr)
              .arg(helpButton != nullptr));
    QObject *ocrTitle = findByName(root, QStringLiteral("ocrSectionTitle"));
    const int screenMaxHeight =
        QGuiApplication::primaryScreen()
            ? QGuiApplication::primaryScreen()->availableGeometry().height()
            : 10000;
    check("settings_dialog_size_limited_to_screen",
          view->height() <= screenMaxHeight && view->width() > 0,
          QStringLiteral("size=%1x%2 maxHeight=%3")
              .arg(view->width()).arg(view->height()).arg(screenMaxHeight));
    QObject *launchCombo = findByName(root, QStringLiteral("launchActionCombo"));
    QObject *autoSaveCheck = findByName(root, QStringLiteral("autoSaveImageCheck"));
    QObject *clipboardCombo = findByName(root, QStringLiteral("clipboardGroupCombo"));
    QObject *printKeyCombo = findByName(root, QStringLiteral("printKeyCombo"));
    QObject *magnifierCombo = findByName(root, QStringLiteral("showMagnifierCombo"));
    QObject *rememberCombo = findByName(root, QStringLiteral("rememberSelectionRectCombo"));
    check("general_page_controls_and_ocr_section",
          ocrTitle && ocrTitle->property("text").toString() == QStringLiteral("Text Recognition (OCR)")
              && ocrTitle->property("level").isValid()
              && ocrTitle->property("level").toInt() == 2
              && findByName(root, QStringLiteral("runningTitle"))
              && findByName(root, QStringLiteral("runningTitle"))->property("level").toInt() == 2
              && findByName(root, QStringLiteral("regionTitle"))
              && findByName(root, QStringLiteral("regionTitle"))->property("level").toInt() == 2
              && findByName(root, QStringLiteral("ocrLanguageLabel"))
              && findByName(root, QStringLiteral("ocrLanguageScroll"))
              && findByName(root, QStringLiteral("closeAfterOcrCheck"))
              && launchCombo && launchCombo->property("count").toInt() == 4
              && autoSaveCheck
              && autoSaveCheck->property("text").toString()
                  == QStringLiteral("Save file to default folder")
              && clipboardCombo && clipboardCombo->property("count").toInt() == 3
              && printKeyCombo && printKeyCombo->property("count").toInt() == 3
              && magnifierCombo && magnifierCombo->property("count").toInt() == 3
              && rememberCombo && rememberCombo->property("count").toInt() == 3,
          QStringLiteral("ocr=%1 launch=%2 clipboard=%3 print=%4 mag=%5 remember=%6")
              .arg(ocrTitle != nullptr)
              .arg(launchCombo ? launchCombo->property("count").toInt() : -1)
              .arg(clipboardCombo ? clipboardCombo->property("count").toInt() : -1)
              .arg(printKeyCombo ? printKeyCombo->property("count").toInt() : -1)
              .arg(magnifierCombo ? magnifierCombo->property("count").toInt() : -1)
              .arg(rememberCombo ? rememberCombo->property("count").toInt() : -1));

    // 2. General: alterações habilitam Apply; Cancel restaura snapshot.
    const int origLaunch = settings->property("launchAction").toInt();
    const bool origAutoSave = settings->property("autoSaveImage").toBool();
    const int origClipboard = settings->property("clipboardGroup").toInt();
    settings->setProperty("launchAction", 2);
    settings->setProperty("autoSaveImage", true);
    settings->setProperty("clipboardGroup", 1);
    settings->setProperty("printKeyRunningAction", 1);
    settings->setProperty("useLightMaskColor", true);
    settings->setProperty("useReleaseToCapture", true);
    settings->setProperty("showMagnifier", 1);
    settings->setProperty("rememberSelectionRect", 1);
    pump(4);
    check("general_changes_enable_apply",
          applyButton->property("enabled").toBool()
              && settings->property("launchAction").toInt() == 2
              && settings->property("autoSaveImage").toBool(),
          QStringLiteral("enabled=%1 launch=%2")
              .arg(applyButton->property("enabled").toString())
              .arg(settings->property("launchAction").toInt()));
    clickByName(root, QStringLiteral("ocrCancelButton"));
    pump(8);
    check("general_cancel_restores_snapshot",
          findPreferencesView() == nullptr
              && settings->property("launchAction").toInt() == origLaunch
              && settings->property("autoSaveImage").toBool() == origAutoSave
              && settings->property("clipboardGroup").toInt() == origClipboard,
          QStringLiteral("launch=%1 autoSave=%2 clipboard=%3")
              .arg(settings->property("launchAction").toInt())
              .arg(settings->property("autoSaveImage").toBool())
              .arg(settings->property("clipboardGroup").toInt()));

    // 3. General: Defaults + Apply.
    view = openPreferences();
    root = view ? view->rootObject() : nullptr;
    if (root) {
        settings->setProperty("launchAction", 2);
        settings->setProperty("autoSaveImage", true);
        settings->setProperty("useLightMaskColor", true);
        pump(3);
        clickByName(root, QStringLiteral("ocrDefaultsButton"));
        pump(4);
        check("general_defaults_restore_page_values",
              settings->property("launchAction").toInt() == 0
                  && !settings->property("autoSaveImage").toBool()
                  && settings->property("clipboardGroup").toInt() == 0
                  && settings->property("printKeyRunningAction").toInt() == 0
                  && !settings->property("useLightMaskColor").toBool()
                  && !settings->property("useReleaseToCapture").toBool()
                  && settings->property("showMagnifier").toInt() == 2
                  && settings->property("rememberSelectionRect").toInt() == 2,
              QStringLiteral("launch=%1 auto=%2 clip=%3 mag=%4 rem=%5")
                  .arg(settings->property("launchAction").toInt())
                  .arg(settings->property("autoSaveImage").toBool())
                  .arg(settings->property("clipboardGroup").toInt())
                  .arg(settings->property("showMagnifier").toInt())
                  .arg(settings->property("rememberSelectionRect").toInt()));
        settings->setProperty("launchAction", 1);
        pump(3);
        clickByName(root, QStringLiteral("ocrApplyButton"));
        pump(5);
        check("general_apply_commits_and_keeps_dialog_open",
              findPreferencesView() != nullptr
                  && settings->property("launchAction").toInt() == 1
                  && !findByName(root, QStringLiteral("ocrApplyButton"))->property("enabled").toBool(),
              QStringLiteral("open=%1 launch=%2")
                  .arg(findPreferencesView() != nullptr)
                  .arg(settings->property("launchAction").toInt()));
        clickByName(root, QStringLiteral("ocrCancelButton"));
        pump(8);
    }

    // 4. Image Saving: formatos/qualidade/preview/auto-extensão/placeholders.
    view = openPreferences();
    root = view ? view->rootObject() : nullptr;
    if (root) {
        root->setProperty("currentPage", QStringLiteral("image"));
        pump(4);
        QObject *formatCombo = findByName(root, QStringLiteral("imageFormatCombo"));
        QObject *qualitySpin = findByName(root, QStringLiteral("imageQualitySpin"));
        QObject *preview = findByName(root, QStringLiteral("imagePreviewLabel"));
        const QString originalFormat = settings->property("preferredImageFormat").toString();
        const QString originalTemplate =
            settings->property("imageFilenameTemplate").toString();
        check("image_page_controls_exist",
              findByName(root, QStringLiteral("imageSaveLocationField"))
                  && findByName(root, QStringLiteral("imageBrowseButton"))
                  && findByName(root, QStringLiteral("imageQualitySlider"))
                  && qualitySpin && formatCombo && preview
                  && findByName(root, QStringLiteral("imageFilenameTemplateField"))
                  && findByName(root, QStringLiteral("imagePlaceholderTable")),
              QStringLiteral("format=%1 quality=%2 preview=%3")
                  .arg(formatCombo != nullptr).arg(qualitySpin != nullptr)
                  .arg(preview != nullptr));
        settings->setProperty("preferredImageFormat", QStringLiteral("png"));
        pump(4);
        const bool pngQualityEnabled = qualitySpin->property("enabled").toBool();
        settings->setProperty("preferredImageFormat", QStringLiteral("jpeg"));
        pump(4);
        const bool jpegQualityEnabled = qualitySpin->property("enabled").toBool();
        settings->setProperty("imageCompressionQuality", 55);
        pump(4);
        check("image_quality_follows_format_capability",
              !pngQualityEnabled && jpegQualityEnabled
                  && qualitySpin->property("value").toInt() == 55
                  && settings->property("imageCompressionQuality").toInt() == 55,
              QStringLiteral("pngEnabled=%1 jpegEnabled=%2 spin=%3")
                  .arg(pngQualityEnabled).arg(jpegQualityEnabled)
                  .arg(qualitySpin->property("value").toInt()));
        auto supportsQuality = [&](const QString &format) {
            bool result = false;
            QMetaObject::invokeMethod(settings, "imageFormatSupportsQuality",
                                      Qt::DirectConnection, Q_RETURN_ARG(bool, result),
                                      Q_ARG(QString, format));
            return result;
        };
        auto formatSupported = [&](const QString &format) {
            bool result = false;
            QMetaObject::invokeMethod(settings, "imageFormatSupported",
                                      Qt::DirectConnection, Q_RETURN_ARG(bool, result),
                                      Q_ARG(QString, format));
            return result;
        };
        const bool jpegSupported = formatSupported(QStringLiteral("jpeg"));
        const bool webpSupported = formatSupported(QStringLiteral("webp"));
        settings->setProperty("preferredImageFormat", QStringLiteral("webp"));
        pump(4);
        const bool webpQualityEnabled = qualitySpin->property("enabled").toBool();
        settings->setProperty("preferredImageFormat", QStringLiteral("jpeg"));
        pump(4);
        check("image_quality_formats_detected",
              !supportsQuality(QStringLiteral("png"))
                  && !supportsQuality(QStringLiteral("exr"))
                  && jpegSupported && supportsQuality(QStringLiteral("jpeg"))
                  && (!webpSupported
                      || (supportsQuality(QStringLiteral("webp")) && webpQualityEnabled))
                  && qualitySpin->property("enabled").toBool(),
              QStringLiteral("png=%1 exr=%2 jpeg=%3/%4 webp=%5/%6 webpSpin=%7 jpegSpin=%8")
                  .arg(supportsQuality(QStringLiteral("png")))
                  .arg(supportsQuality(QStringLiteral("exr")))
                  .arg(jpegSupported)
                  .arg(supportsQuality(QStringLiteral("jpeg")))
                  .arg(webpSupported)
                  .arg(supportsQuality(QStringLiteral("webp")))
                  .arg(webpQualityEnabled)
                  .arg(qualitySpin->property("enabled").toBool()));
        settings->setProperty("imageFilenameTemplate", QStringLiteral("Shot_<yyyy>"));
        pump(4);
        const QString shotPreview = settings->property("imageSavePreview").toString();
        settings->setProperty("imageFilenameTemplate", QStringLiteral("Foto.webp"));
        pump(4);
        check("image_extension_autodetect_and_preview",
              shotPreview.contains(QStringLiteral("Shot_")) && shotPreview.endsWith(QStringLiteral(".jpg"))
                  && settings->property("imageFilenameTemplate").toString() == QStringLiteral("Foto")
                  && settings->property("preferredImageFormat").toString() == QStringLiteral("webp")
                  && settings->property("imageSavePreview").toString().contains(QStringLiteral("Foto"))
                  && settings->property("imageSavePreview").toString().endsWith(QStringLiteral(".webp")),
              QStringLiteral("shotPreview=%1 template=%2 format=%3 preview=%4")
                  .arg(shotPreview)
                  .arg(settings->property("imageFilenameTemplate").toString())
                  .arg(settings->property("preferredImageFormat").toString())
                  .arg(settings->property("imageSavePreview").toString()));

        QObject *table = findByName(root, QStringLiteral("imagePlaceholderTable"));
        QObject *tableLabel = findByName(table, QStringLiteral("placeholderTableLabel"));
        const QString collapsed = tableLabel ? tableLabel->property("text").toString() : QString();
        if (table) {
            table->setProperty("showExtras", true);
            pump(4);
        }
        const QString expanded = tableLabel ? tableLabel->property("text").toString() : QString();
        bool linkInvoked = false;
        if (table) {
            linkInvoked = QMetaObject::invokeMethod(table, "activateLink",
                                                   Q_ARG(QVariant, QStringLiteral("yyyy")));
            pump(3);
        }
        const QString templAfterLink = settings->property("imageFilenameTemplate").toString();
        check("image_placeholder_table_expand_and_insert",
              collapsed.contains(QStringLiteral("yyyy"))
                  && collapsed.contains(QStringLiteral("Year (4 digit)"))
                  && collapsed.contains(QStringLiteral("Show More"))
                  && expanded.contains(QStringLiteral("UnixTime"))
                  && expanded.contains(QStringLiteral("Show Fewer"))
                  && linkInvoked && templAfterLink.contains(QStringLiteral("<yyyy>")),
              QStringLiteral("collapsedHasYyyy=%1 expandedHasUnix=%2 invoked=%3 template=%4")
                  .arg(collapsed.contains(QStringLiteral("yyyy")))
                  .arg(expanded.contains(QStringLiteral("UnixTime")))
                  .arg(linkInvoked).arg(templAfterLink));

        clickByName(root, QStringLiteral("ocrCancelButton"));
        pump(8);
        check("image_cancel_restores_format_and_template",
              settings->property("preferredImageFormat").toString() == originalFormat
                  && settings->property("imageFilenameTemplate").toString() == originalTemplate,
              QStringLiteral("format=%1 template=%2")
                  .arg(settings->property("preferredImageFormat").toString())
                  .arg(settings->property("imageFilenameTemplate").toString()));
    }

    // 5. Video Saving: formato/preview/auto-extensão.
    view = openPreferences();
    root = view ? view->rootObject() : nullptr;
    if (root) {
        root->setProperty("currentPage", QStringLiteral("video"));
        pump(4);
        const int originalVideoFormat = settings->property("preferredVideoFormat").toInt();
        const QString originalVideoTemplate =
            settings->property("videoFilenameTemplate").toString();
        settings->setProperty("videoFilenameTemplate", QStringLiteral("Clip.mp4"));
        pump(4);
        const bool mp4Ok =
            settings->property("videoFilenameTemplate").toString() == QStringLiteral("Clip")
            && settings->property("preferredVideoFormat").toInt() == 2
            && settings->property("videoSavePreview").toString().endsWith(QStringLiteral(".mp4"));
        settings->setProperty("preferredVideoFormat", 8);
        pump(4);
        QObject *formatCombo = findByName(root, QStringLiteral("videoFormatCombo"));
        QObject *preview = findByName(root, QStringLiteral("videoPreviewLabel"));
        check("video_page_format_extension_and_preview",
              findByName(root, QStringLiteral("videoSaveLocationField"))
                  && findByName(root, QStringLiteral("videoBrowseButton"))
                  && findByName(root, QStringLiteral("videoFilenameTemplateField"))
                  && formatCombo && formatCombo->property("count").toInt() == 4
                  && preview && preview->property("text").toString().contains(QStringLiteral("Clip"))
                  && mp4Ok
                  && settings->property("videoSavePreview").toString().endsWith(QStringLiteral(".gif")),
              QStringLiteral("mp4Ok=%1 preview=%2 count=%3")
                  .arg(mp4Ok)
                  .arg(preview ? preview->property("text").toString() : QStringLiteral("?"))
                  .arg(formatCombo ? formatCombo->property("count").toInt() : -1));
        clickByName(root, QStringLiteral("ocrCancelButton"));
        pump(8);
        check("video_cancel_restores_format_and_template",
              settings->property("preferredVideoFormat").toInt() == originalVideoFormat
                  && settings->property("videoFilenameTemplate").toString() == originalVideoTemplate,
              QStringLiteral("format=%1 template=%2")
                  .arg(settings->property("preferredVideoFormat").toInt())
                  .arg(settings->property("videoFilenameTemplate").toString()));
    }

    // 6. Shortcuts: 10 ações, edição, Apply/Cancel/Defaults (SET-29/30).
    view = openPreferences();
    root = view ? view->rootObject() : nullptr;
    if (root) {
        root->setProperty("currentPage", QStringLiteral("shortcuts"));
        pump(5);
        QStringList internals;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "actionInternalNames", Qt::DirectConnection,
                                      Q_RETURN_ARG(QStringList, internals));
        }
        check("shortcuts_page_lists_ten_actions",
              shortcuts && shortcuts->property("revision").isValid()
                  && findByText(root, QStringLiteral("Launch Spectacle"))
                  && findByText(root, QStringLiteral("Capture Entire Desktop"))
                  && findByText(root, QStringLiteral("Start/Stop Region Recording"))
                  && findByText(root, QStringLiteral("Launch Spectacle without capturing"))
                  && internals.size() == 10
                  && internals.value(0) == QStringLiteral("_launch")
                  && internals.value(8) == QStringLiteral("RecordRegion"),
              QStringLiteral("internals=%1").arg(internals.join(QStringLiteral(","))));
        bool setOk = false;
        if (shortcuts) {
            const QString key = QStringLiteral("Ctrl+Alt+L");
            setOk = QMetaObject::invokeMethod(shortcuts, "setKeysText", Qt::DirectConnection,
                                              Q_RETURN_ARG(bool, setOk),
                                              Q_ARG(int, 0), Q_ARG(QString, key));
        }
        pump(4);
        QObject *apply2 = findByName(root, QStringLiteral("ocrApplyButton"));
        check("shortcuts_edit_marks_modified_and_enables_apply",
              setOk && shortcuts && shortcuts->property("modified").toBool()
                  && apply2 && apply2->property("enabled").toBool(),
              QStringLiteral("set=%1 modified=%2 enabled=%3")
                  .arg(setOk)
                  .arg(shortcuts ? shortcuts->property("modified").toBool() : false)
                  .arg(apply2 ? apply2->property("enabled").toBool() : false));
        if (apply2) {
            clickByName(root, QStringLiteral("ocrApplyButton"));
            pump(5);
        }
        QString savedAfterApply;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "savedKeysText", Qt::DirectConnection,
                                      Q_RETURN_ARG(QString, savedAfterApply), Q_ARG(int, 0));
        }
        bool recordSet = false;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "setKeysText", Qt::DirectConnection,
                                      Q_RETURN_ARG(bool, recordSet),
                                      Q_ARG(int, 8), Q_ARG(QString, QStringLiteral("Meta+F11")));
        }
        pump(4);
        clickByName(root, QStringLiteral("ocrCancelButton"));
        pump(8);
        QString recordAfterCancel;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "keysText", Qt::DirectConnection,
                                      Q_RETURN_ARG(QString, recordAfterCancel), Q_ARG(int, 8));
        }
        check("shortcuts_apply_commits_and_cancel_reverts",
              shortcuts && savedAfterApply == QStringLiteral("Ctrl+Alt+L")
                  && !shortcuts->property("modified").toBool()
                  && recordSet
                  && recordAfterCancel == QStringLiteral("Meta+Shift+R, Meta+R"),
              QStringLiteral("saved=%1 modified=%2 recordAfterCancel=%3")
                  .arg(savedAfterApply)
                  .arg(shortcuts ? shortcuts->property("modified").toBool() : true)
                  .arg(recordAfterCancel));
    }

    // Shortcuts Defaults + invalid input.
    view = openPreferences();
    root = view ? view->rootObject() : nullptr;
    if (root) {
        root->setProperty("currentPage", QStringLiteral("shortcuts"));
        pump(4);
        bool invalidOk = true;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "setKeysText", Qt::DirectConnection,
                                      Q_RETURN_ARG(bool, invalidOk),
                                      Q_ARG(int, 0), Q_ARG(QString, QStringLiteral("Meta+Nope")));
        }
        clickByName(root, QStringLiteral("ocrDefaultsButton"));
        pump(5);
        QString keysAfterDefaults;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "keysText", Qt::DirectConnection,
                                      Q_RETURN_ARG(QString, keysAfterDefaults), Q_ARG(int, 0));
        }
        const bool modifiedAfterDefaults =
            shortcuts && shortcuts->property("modified").toBool();
        clickByName(root, QStringLiteral("ocrCancelButton"));
        pump(8);
        QString keysAfterCancel;
        if (shortcuts) {
            QMetaObject::invokeMethod(shortcuts, "keysText", Qt::DirectConnection,
                                      Q_RETURN_ARG(QString, keysAfterCancel), Q_ARG(int, 0));
        }
        check("shortcuts_defaults_and_invalid_rejected",
              !invalidOk && keysAfterDefaults == QStringLiteral("Print, Meta+Shift+S")
                  && modifiedAfterDefaults
                  && keysAfterCancel == QStringLiteral("Ctrl+Alt+L"),
              QStringLiteral("invalid=%1 defaults=[%2] modified=%3 cancel=[%4]")
                  .arg(invalidOk).arg(keysAfterDefaults).arg(modifiedAfterDefaults)
                  .arg(keysAfterCancel));
    }

    // 6a. Diálogo topmost quando a janela ativa é topmost (SET-03).
    {
        QQuickView topmostParent;
        topmostParent.setFlag(Qt::WindowStaysOnTopHint, true);
        topmostParent.resize(120, 90);
        topmostParent.show();
        topmostParent.requestActivate();
        pump(8);
        view = openPreferences();
        const bool topmostFollows =
            view && view->flags().testFlag(Qt::WindowStaysOnTopHint);
        if (view) {
            clickByName(view->rootObject(), QStringLiteral("ocrCancelButton"));
            pump(8);
        }
        topmostParent.close();
        pump(6);
        check("settings_dialog_topmost_follows_parent", topmostFollows);
    }

    // 6b. Wayland: opção "Return focus to Spectacle" é removida (SET-08).
    {
        const QByteArray oldSession = qgetenv("XDG_SESSION_TYPE");
        qputenv("XDG_SESSION_TYPE", QByteArrayLiteral("wayland"));
        view = openPreferences();
        root = view ? view->rootObject() : nullptr;
        bool waylandOk = false;
        if (root) {
            QObject *printKey = findByName(root, QStringLiteral("printKeyCombo"));
            waylandOk = printKey && printKey->property("count").toInt() == 2;
            clickByName(root, QStringLiteral("ocrCancelButton"));
            pump(8);
        }
        if (oldSession.isNull()) {
            qunsetenv("XDG_SESSION_TYPE");
        } else {
            qputenv("XDG_SESSION_TYPE", oldSession);
        }
        check("general_wayland_hides_focus_window_option", waylandOk);
    }

    // 7. Fiação Options → Configure Spectacle… e Help → About.
    CaptureWindow options;
    options.resize(640, 640);
    const bool optionsLoaded = options.loadPage(QStringLiteral("OptionsHarness.qml"), false, false);
    check("options_harness_load_for_wiring", optionsLoaded);
    if (optionsLoaded) {
        options.show();
        pump(6);
        QQmlEngine *menuEngine = options.engine();
        QObject *anchor = static_cast<QObject *>(options.overlayRoot());
        QObject *optionsMenu = singleton(menuEngine, "OptionsMenu");
        if (optionsMenu) {
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu = findQMenuContaining(QStringLiteral("Configure Spectacle…"));
            QAction *prefsAction = findMenuAction(menu, QStringLiteral("Configure Spectacle…"));
            if (prefsAction) {
                prefsAction->trigger();
            }
            pump(10);
            QQuickView *prefsView = findPreferencesView();
            check("options_preferences_action_opens_settings_dialog",
                  menu && prefsAction && prefsView
                      && prefsView->rootObject()->objectName()
                          == QStringLiteral("ocrPreferencesDialog"),
                  QStringLiteral("menu=%1 action=%2 view=%3")
                      .arg(menu != nullptr).arg(prefsAction != nullptr)
                      .arg(prefsView != nullptr));
            if (prefsView) {
                clickByName(prefsView->rootObject(), QStringLiteral("ocrCancelButton"));
                pump(8);
            }
            if (menu) {
                menu->hide();
            }
            pump(4);
        }
        QObject *helpMenu = singleton(menuEngine, "HelpMenu");
        if (helpMenu) {
            options.show();
            pump(4);
            QMetaObject::invokeMethod(helpMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu = findQMenuContaining(QStringLiteral("About Spectacle…"));
            QAction *aboutAction = findMenuAction(menu, QStringLiteral("About Spectacle…"));
            if (aboutAction) {
                aboutAction->trigger();
            }
            pump(10);
            QMessageBox *box = nullptr;
            for (QWidget *widget : QApplication::topLevelWidgets()) {
                if (auto *candidate = qobject_cast<QMessageBox *>(widget)) {
                    if (candidate->isVisible()
                        && candidate->windowTitle() == QStringLiteral("About Spectacle")) {
                        box = candidate;
                        break;
                    }
                }
            }
            check("help_menu_about_opens_dialog",
                  menu && aboutAction && box != nullptr
                      && box->text().contains(QStringLiteral("Spectacle 2.0.0")),
                  QStringLiteral("menu=%1 action=%2 box=%3")
                      .arg(menu != nullptr).arg(aboutAction != nullptr).arg(box != nullptr));
            if (box) {
                box->reject();
            }
            pump(4);
            if (menu) {
                menu->hide();
            }
            pump(4);
        }
        options.close();
        pump(4);
    }

    pump(6);
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    pump(6);
    qInfo().noquote() << "SETTINGS_DIALOG_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
