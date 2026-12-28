#include "i18n_selftest.h"

#include <QAction>
#include <QApplication>
#include <QCoreApplication>
#include <QDialog>
#include <QDoubleSpinBox>
#include <QEventLoop>
#include <QFile>
#include <QFont>
#include <QColor>
#include <QGuiApplication>
#include <QIcon>
#include <QPalette>
#include <QLabel>
#include <QLocale>
#include <QMenu>
#include <QMessageBox>
#include <QMetaObject>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQmlExpression>
#include <QStandardPaths>
#include <QStringList>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QWidget>
#include <QWidgetAction>
#include <QWindow>

#include "capture_window.h"
#include "core_factory.h"
#include "export_shim.h"
#include "ocr_shim.h"
#include "spectacle-qt/src/qt_ffi.cxx.h"
#include "recording_shim.h"

namespace {
void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QEventLoop loop;
        QTimer::singleShot(12, &loop, &QEventLoop::quit);
        loop.exec();
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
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

QStringList collectTexts(QObject *root)
{
    QStringList texts;
    QList<QObject *> objects;
    collectObjects(root, objects);
    for (QObject *object : objects) {
        const QMetaObject *mo = object->metaObject();
        if (mo->indexOfProperty("text") >= 0) {
            const QString text = object->property("text").toString();
            if (!text.isEmpty() && !texts.contains(text)) {
                texts.append(text);
            }
        }
    }
    return texts;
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

QMessageBox *findErrorDialog()
{
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (widget->objectName() == QStringLiteral("spectacleErrorMessageDialog")
            && widget->isVisible()) {
            return qobject_cast<QMessageBox *>(widget);
        }
    }
    return nullptr;
}
} // namespace

int spectacle_qt_i18n_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "I18N_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "I18N_TEST FAIL" << name << "detail=" << detail;
        }
    };

    const QStringList languages = spectacle_qt_i18n_available_languages();
    qInfo().noquote() << "I18N_LANGUAGES count=" << languages.size()
                      << "sample=" << languages.mid(0, 6).join(QStringLiteral(","));
    check("available_languages_58",
          languages.contains(QStringLiteral("pt_BR"))
              && languages.contains(QStringLiteral("en_GB"))
              && languages.size() >= 58,
          QStringLiteral("count=%1 has_pt_BR=%2 has_en_GB=%3")
              .arg(languages.size())
              .arg(languages.contains(QStringLiteral("pt_BR")))
              .arg(languages.contains(QStringLiteral("en_GB"))));

    check("rust_translate_new_f7_strings",
          spectacle_qt_i18n_text(QStringLiteral("@action"),
                                 QStringLiteral("Spectacle Handbook"))
                  == QStringLiteral("Manual do Spectacle")
              && spectacle_qt_i18n_text(QStringLiteral("@action"),
                                        QStringLiteral("Print…"))
                  == QStringLiteral("Imprimir…")
              && spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("Apply"))
                  == QStringLiteral("Aplicar")
              && spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("Cut"))
                  == QStringLiteral("Recortar")
              && spectacle_qt_i18n_text(QStringLiteral("@info"),
                                        QStringLiteral("Saving image…"))
                  == QStringLiteral("Salvando imagem…"),
          QStringLiteral("handbook=%1 print=%2 apply=%3 cut=%4 saving=%5")
              .arg(spectacle_qt_i18n_text(QStringLiteral("@action"),
                                          QStringLiteral("Spectacle Handbook")),
                   spectacle_qt_i18n_text(QStringLiteral("@action"),
                                          QStringLiteral("Print…")),
                   spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("Apply")),
                   spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("Cut")),
                   spectacle_qt_i18n_text(QStringLiteral("@info"),
                                          QStringLiteral("Saving image…"))));

    const QString oneSecond = spectacle_qt_i18n_text_plural(
        QStringLiteral("@title:window"),
        QStringLiteral("%1 second"),
        QStringLiteral("%1 seconds"),
        1);
    const QString twoSeconds = spectacle_qt_i18n_text_plural(
        QStringLiteral("@title:window"),
        QStringLiteral("%1 second"),
        QStringLiteral("%1 seconds"),
        2);
    check("plural_and_context_translations",
          oneSecond == QStringLiteral("1 segundo")
              && twoSeconds == QStringLiteral("2 segundos")
              && spectacle_qt_i18n_text(QStringLiteral("@option:check for screenshots"),
                                        QStringLiteral("Include mouse pointer"))
                  == QStringLiteral("Incluir ponteiro do mouse")
              && spectacle_qt_i18n_text(QStringLiteral("@action in capture mode section"),
                                        QStringLiteral("Active Window"))
                  == QStringLiteral("Janela ativa")
              && spectacle_qt_i18n_text_any(
                     QStringLiteral("Cannot save an empty screenshot image."))
                  == QStringLiteral("Não é possível salvar uma captura de imagem vazia.")
              && spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("About KDE"))
                  == QStringLiteral("Sobre o KDE"),
          QStringLiteral("one=%1 two=%2 pointer=%3 active=%4 empty=%5 about=%6")
              .arg(oneSecond, twoSeconds,
                   spectacle_qt_i18n_text(QStringLiteral("@option:check for screenshots"),
                                          QStringLiteral("Include mouse pointer")),
                   spectacle_qt_i18n_text(QStringLiteral("@action in capture mode section"),
                                          QStringLiteral("Active Window")),
                   spectacle_qt_i18n_text_any(
                       QStringLiteral("Cannot save an empty screenshot image.")),
                   spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("About KDE"))));


    // QML: DialogPage traduzida (I18N-02), plural e número decimal (I18N-07/08).
    CaptureWindow dialog;
    const bool dialogLoaded = dialog.loadDialog();
    check("dialog_load", dialogLoaded);
    if (dialogLoaded) {
        dialog.show();
        pump(8);
        check("native_text_rendering_enabled",
              QQuickWindow::textRenderType() == QQuickWindow::NativeTextRendering);
        dialog.applyTitlePreset(CaptureWindow::Unsaved);
        check("window_title_preset_translated",
              dialog.title() == QStringLiteral("Não salva*"), dialog.title());
        const QStringList dialogTexts = collectTexts(dialog.overlayRoot());
        const QString joined = dialogTexts.join(QStringLiteral("|"));
        check("qml_dialog_pt_BR_texts",
              joined.contains(QStringLiteral("Capturar imagem:"))
                  && joined.contains(QStringLiteral("Opções"))
                  && joined.contains(QStringLiteral("Incluir ponteiro do mouse"))
                  && joined.contains(QStringLiteral("Atraso:"))
                  && joined.contains(QStringLiteral("Sem atraso"))
                  && joined.contains(QStringLiteral("Configurar Spectacle…"))
                  && joined.contains(QStringLiteral("Ajuda"))
                  && !joined.contains(QStringLiteral("Take a Screenshot:")),
              joined.left(500));

        QQmlEngine *engine = dialog.engine();
        QObject *settings = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        if (settings) {
            // EXP-20: defaults do primeiro uso traduzidos e persistidos uma vez.
            const QString imageTemplate = settings->property("imageFilenameTemplate").toString();
            const QString videoTemplate = settings->property("videoFilenameTemplate").toString();
            const QString imageLocation = settings->property("imageSaveLocation").toString();
            const QString videoLocation = settings->property("videoSaveLocation").toString();
            bool savedConfig = false;
            QMetaObject::invokeMethod(settings, "saveNow", Qt::DirectConnection,
                                      Q_RETURN_ARG(bool, savedConfig));
            const QString configText =
                QString::fromUtf8([&] {
                    QFile file(QString::fromLocal8Bit(qgetenv("SPECTACLE_CONFIG")));
                    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
                }());
            check("first_run_localized_defaults_once_pt_BR",
                  imageTemplate.startsWith(QStringLiteral("Captura_de_tela_"))
                      && videoTemplate.startsWith(QStringLiteral("Gravação_de_tela_"))
                      && imageLocation.contains(QStringLiteral("Capturas de tela"))
                      && videoLocation.contains(QStringLiteral("Capturas de vídeo"))
                      && savedConfig
                      && configText.contains(QStringLiteral("translatedScreenshotsFolder=Capturas de tela"))
                      && configText.contains(QStringLiteral("translatedScreencastsFolder=Capturas de vídeo"))
                      && configText.contains(QStringLiteral("imageFilenameTemplate=Captura_de_tela_<yyyy>"))
                      && configText.contains(QStringLiteral("videoFilenameTemplate=Gravação_de_tela_<yyyy>")),
                  QStringLiteral("imgTemplate=[%1] videoTemplate=[%2] imgLoc=[%3] videoLoc=[%4] saved=%5 cfg=%6")
                      .arg(imageTemplate, videoTemplate, imageLocation, videoLocation)
                      .arg(savedConfig).arg(configText.left(600)));
            settings->setProperty("captureDelay", 1.5);
            pump(6);
            const QStringList delayedTexts = collectTexts(dialog.overlayRoot());
            const QString delayedJoined = delayedTexts.join(QStringLiteral("|"));
            check("locale_decimal_seconds_pt_BR",
                  delayedJoined.contains(QStringLiteral("1,5")) && delayedJoined.contains(QStringLiteral("segundo")),
                  delayedJoined.left(400));
            settings->setProperty("captureDelay", 0.0);
            pump(4);
        }
        const QString month = spectacle_qt_format_date_token(0, QStringLiteral("MMMM"));
        check("locale_date_token_pt_BR",
              month.compare(QStringLiteral("janeiro"), Qt::CaseInsensitive) == 0, month);

        QObject *anchor = static_cast<QObject *>(dialog.overlayRoot());
        QObject *optionsMenu = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("OptionsMenu"));
        if (optionsMenu) {
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, anchor));
            pump(8);
            QMenu *menu = findSpectacleMenu(optionsMenu);
            QStringList actionTexts;
            QString pointerTip;
            QLabel *delayLabel = nullptr;
            QDoubleSpinBox *delaySpin = nullptr;
            QAction *helpSubmenuAction = nullptr;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    if (!action->text().isEmpty()) {
                        actionTexts.append(action->text());
                    }
                    if (action->text() == QStringLiteral("Incluir ponteiro do mouse")
                        && pointerTip.isEmpty()) {
                        pointerTip = action->toolTip();
                    }
                    if (action->text() == QStringLiteral("Ajuda")) {
                        helpSubmenuAction = action;
                    }
                    if (qobject_cast<QWidgetAction *>(action)) {
                        auto *widgetAction = qobject_cast<QWidgetAction *>(action);
                        if (widgetAction->defaultWidget()) {
                            delayLabel = widgetAction->defaultWidget()->findChild<QLabel *>();
                            delaySpin = widgetAction->defaultWidget()->findChild<QDoubleSpinBox *>(
                                QStringLiteral("spectacleDelaySpinBox"));
                        }
                    }
                }
            }
            QStringList helpTexts;
            if (helpSubmenuAction && helpSubmenuAction->menu()) {
                for (QAction *action : helpSubmenuAction->menu()->actions()) {
                    if (!action->isSeparator() && !action->text().isEmpty()) {
                        helpTexts.append(action->text());
                    }
                }
            }
            check("rust_options_menu_pt_BR",
                  menu && actionTexts.contains(QStringLiteral("Incluir ponteiro do mouse"))
                      && actionTexts.contains(QStringLiteral("Sair após salvar ou copiar manualmente"))
                      && actionTexts.contains(QStringLiteral("Ajuda"))
                      && pointerTip == QStringLiteral("Mostra o ponteiro do mouse na imagem capturada")
                      && delayLabel && delayLabel->text() == QStringLiteral("Atraso:")
                      && delaySpin && delaySpin->specialValueText() == QStringLiteral("Sem atraso"),
                  QStringLiteral("actions=%1 tip=%2 label=%3 special=%4")
                      .arg(actionTexts.join(QStringLiteral("|")), pointerTip,
                           delayLabel ? delayLabel->text() : QString(),
                           delaySpin ? delaySpin->specialValueText() : QString()));
            check("rust_help_submenu_pt_BR",
                  helpTexts.contains(QStringLiteral("Manual do Spectacle"))
                      && helpTexts.contains(QStringLiteral("O que é isto?"))
                      && helpTexts.contains(QStringLiteral("Relatar falha…"))
                      && helpTexts.contains(QStringLiteral("Trocar o idioma do aplicativo…"))
                      && helpTexts.contains(QStringLiteral("Sobre o Spectacle…"))
                      && helpTexts.contains(QStringLiteral("Sobre o KDE…")),
                  helpTexts.join(QStringLiteral("|")));
            if (menu) {
                menu->hide();
            }
            pump(4);
            optionsMenu->setProperty("visible", false);
            pump(2);
        }

        QObject *shortcutEditor = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ShortcutsEditor"));
        if (shortcutEditor) {
            QStringList shortcutLabels;
            for (int i = 0; i < 10; ++i) {
                QString label;
                QMetaObject::invokeMethod(shortcutEditor, "actionLabel", Qt::DirectConnection,
                                          Q_RETURN_ARG(QString, label), Q_ARG(int, i));
                shortcutLabels.append(label);
            }
            check("shortcut_labels_pt_BR",
                  shortcutLabels.value(0) == QStringLiteral("Executar o Spectacle")
                      && shortcutLabels.value(1)
                          == QStringLiteral("Capturar toda a área de trabalho")
                      && shortcutLabels.value(3) == QStringLiteral("Capturar a janela ativa"),
                  shortcutLabels.join(QStringLiteral("|")));
        }

        QObject *screenshotMenu = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ScreenshotModeMenu"));
        QObject *recordingMenu = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("RecordingModeMenu"));
        auto menuLabels = [&](QObject *menuObject) {
            QStringList labels;
            if (!menuObject) {
                return labels;
            }
            QMetaObject::invokeMethod(menuObject, "popup", Q_ARG(QObject *, anchor));
            pump(8);
            if (QMenu *menu = findSpectacleMenu(menuObject)) {
                for (QAction *action : menu->actions()) {
                    labels.append(action->text());
                }
                menu->hide();
            }
            pump(2);
            menuObject->setProperty("visible", false);
            pump(2);
            return labels;
        };
        const QStringList captureLabels = menuLabels(screenshotMenu);
        check("capture_mode_menu_pt_BR",
              captureLabels.contains(QStringLiteral("Região retangular"))
                  && captureLabels.contains(QStringLiteral("Todas as telas"))
                  && captureLabels.contains(QStringLiteral("Janela ativa"))
                  && captureLabels.contains(QStringLiteral("Janela sob o cursor")),
              captureLabels.join(QStringLiteral("|")));
        const QStringList recordingLabels = menuLabels(recordingMenu);
        check("recording_mode_menu_pt_BR",
              recordingLabels.contains(QStringLiteral("Região retangular"))
                  && recordingLabels.contains(QStringLiteral("Tela inteira"))
                  && recordingLabels.contains(QStringLiteral("Janela")),
              recordingLabels.join(QStringLiteral("|")));

        // Notificações traduzidas (I18N-13).
        spectacle_qt_recording_notify_started(false);
        check("recording_notification_pt_BR",
              spectacle_qt_recording_last_notification_title()
                      == QStringLiteral("O Spectacle está gravando")
                  && spectacle_qt_recording_last_notification_text().startsWith(
                      QStringLiteral("Para finalizar a gravação")),
              spectacle_qt_recording_last_notification_title() + QStringLiteral(" / ")
                  + spectacle_qt_recording_last_notification_text());
        spectacle_qt_recording_notify_save_in_progress();
        check("recording_finishing_notification_pt_BR",
              spectacle_qt_recording_last_notification_title()
                      == QStringLiteral("O Spectacle está finalizando a gravação")
                  && spectacle_qt_recording_last_notification_text()
                      == QStringLiteral("Aguarde"),
              spectacle_qt_recording_last_notification_title() + QStringLiteral(" / ")
                  + spectacle_qt_recording_last_notification_text());

        const QString picturesDir =
            QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
        const QString shotUrl =
            QUrl::fromLocalFile(picturesDir + QStringLiteral("/shot.png")).toString();
        spectacle_qt_export_notify_screenshot(
            1,
            shotUrl,
            spectacle_qt_i18n_text(QStringLiteral("@action in capture mode section"),
                                   QStringLiteral("All Screens")),
            QUrl::fromLocalFile(picturesDir).toString() + QStringLiteral("/"));
        check("screenshot_notification_pt_BR",
              spectacle_qt_export_last_notification_title() == QStringLiteral("Todas as telas")
                  && spectacle_qt_export_last_notification_text().contains(
                      QStringLiteral("Uma imagem foi salva como 'shot.png'"))
                  && spectacle_qt_export_last_notification_text().contains(
                      QStringLiteral("Imagens"))
                  && spectacle_qt_export_last_notification_actions()
                      == QStringList({QStringLiteral("Abrir"), QStringLiteral("Anotar")}),
              spectacle_qt_export_last_notification_text() + QStringLiteral(" / ")
                  + spectacle_qt_export_last_notification_actions().join(QStringLiteral(",")));

        spectacle_qt_ocr_notify_text_extracted(QStringLiteral("texto"),
                                               QStringLiteral("corpo da notificação"));
        check("ocr_notification_pt_BR",
              spectacle_qt_ocr_last_notification_title() == QStringLiteral("Texto extraído")
                  && spectacle_qt_ocr_last_notification_action_label()
                      == QStringLiteral("Abrir em editor de texto"),
              spectacle_qt_ocr_last_notification_title() + QStringLiteral(" / ")
                  + spectacle_qt_ocr_last_notification_action_label());

        // Erro do ExportManager traduzido + diálogo GUI (I18N-03 / MNU-24).
        QObject *exportManager = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ExportManager"));
        if (exportManager) {
            exportManager->setProperty("startMode", 0);
            QMetaObject::invokeMethod(exportManager, "clearImage", Qt::DirectConnection);
            bool exported = false;
            QMetaObject::invokeMethod(exportManager, "exportImage", Qt::DirectConnection,
                                      Q_RETURN_ARG(bool, exported), Q_ARG(int, 1),
                                      Q_ARG(QString, QString()));
            pump(4);
            QPointer<QMessageBox> errorBox = findErrorDialog();
            const QString lastError = exportManager->property("lastError").toString();
            check("export_error_pt_BR",
                  !exported
                      && lastError
                          == QStringLiteral("Não é possível salvar uma captura de imagem vazia.")
                      && errorBox != nullptr
                      && errorBox->text() == lastError,
                  QStringLiteral("ok=%1 err=%2 dialog=%3")
                      .arg(exported).arg(lastError).arg(errorBox != nullptr));
            if (errorBox) {
                errorBox->close();
            }
            pump(4);
            exportManager->setProperty("startMode", 2);
        }

        // RTL (I18N-05): LayoutMirroring.enabled segue layoutDirection.
        QQuickItem *rootItem = dialog.overlayRoot();
        QQmlContext *itemContext = QQmlEngine::contextForObject(rootItem);
        QQmlExpression mirrorExpr(itemContext, rootItem,
                                  QStringLiteral("LayoutMirroring.enabled"));
        const QVariant mirrorLtr = mirrorExpr.evaluate();
        QGuiApplication::setLayoutDirection(Qt::RightToLeft);
        pump(4);
        QQmlExpression mirrorExprRtl(itemContext, rootItem,
                                     QStringLiteral("LayoutMirroring.enabled"));
        const QVariant mirrorRtl = mirrorExprRtl.evaluate();
        check("rtl_layout_mirroring",
              !mirrorExpr.hasError() && !mirrorLtr.toBool() && mirrorRtl.toBool(),
              QStringLiteral("ltr=%1 rtl=%2 err=%3")
                  .arg(mirrorLtr.toString(), mirrorRtl.toString(),
                       mirrorExprRtl.error().toString()));
        QGuiApplication::setLayoutDirection(Qt::LeftToRight);
        pump(4);

        // I18N-09: Accessible.role/name em botões e mensagens inline.
        {
            QList<QObject *> objects;
            collectObjects(dialog.overlayRoot(), objects);
            QObject *accessibleButton = nullptr;
            for (QObject *object : objects) {
                if (QString::fromLatin1(object->metaObject()->className()).contains(QStringLiteral("ToolButton"))
                    && object->property("text").toString() == QStringLiteral("Ajuda")) {
                    accessibleButton = object;
                    break;
                }
            }
            bool buttonAccessible = false;
            QString buttonDetail;
            if (accessibleButton) {
                QQmlExpression expr(QQmlEngine::contextForObject(accessibleButton),
                                    accessibleButton,
                                    QStringLiteral("(Accessible.role === Accessible.Button || Accessible.role === Accessible.ButtonMenu) && Accessible.name.length > 0"));
                buttonAccessible = expr.evaluate().toBool();
                buttonDetail = expr.error().toString();
            }
            check("accessibility_tool_button_role_name", buttonAccessible, buttonDetail);

            QObject *inlineMessages = engine->singletonInstance<QObject *>(
                QStringLiteral("org.kde.spectacle.private"), QStringLiteral("InlineMessageModel"));
            bool inlineAccessible = false;
            QString inlineDetail;
            if (inlineMessages) {
                QMetaObject::invokeMethod(inlineMessages, "pushMessage", Qt::DirectConnection,
                                          Q_ARG(QString, QStringLiteral("Erro acessível")),
                                          Q_ARG(QVariant, QVariant()), Q_ARG(int, 2),
                                          Q_ARG(int, 0), Q_ARG(int, 0), Q_ARG(int, 0));
                pump(6);
                QList<QObject *> afterPush;
                collectObjects(dialog.overlayRoot(), afterPush);
                QObject *messageItem = nullptr;
                for (QObject *object : afterPush) {
                    if (object->metaObject()->indexOfProperty("text") >= 0
                        && object->property("text").toString() == QStringLiteral("Erro acessível")) {
                        messageItem = object;
                        break;
                    }
                }
                if (messageItem) {
                    QQmlExpression expr(QQmlEngine::contextForObject(messageItem), messageItem,
                                        QStringLiteral("Accessible.role === Accessible.AlertMessage && Accessible.name.length > 0"));
                    inlineAccessible = expr.evaluate().toBool();
                    inlineDetail = expr.error().toString();
                }
                QMetaObject::invokeMethod(inlineMessages, "clear", Qt::DirectConnection);
                pump(4);
            }
            check("accessibility_inline_message_alert", inlineAccessible, inlineDetail);

            QQmlExpression focusExpr(QQmlEngine::contextForObject(dialog.overlayRoot()),
                                     dialog.overlayRoot(), QStringLiteral("focus === true"));
            check("accessibility_dialog_root_focus", focusExpr.evaluate().toBool(),
                  focusExpr.error().toString());
        }

        // I18N-11: métricas de texto relativas e alturas escaláveis (QmlUtils).
        {
            QQmlExpression metricsExpr(QQmlEngine::contextForObject(dialog.overlayRoot()),
                                       dialog.overlayRoot(),
                                       QStringLiteral("QmlUtils.fontMetrics.height > 0 && QmlUtils.iconTextButtonHeight > 0 && QmlUtils.textOnlyButtonHeight > 0"));
            check("text_metrics_and_scalable_button_sizes",
                  metricsExpr.evaluate().toBool(), metricsExpr.error().toString());
        }

        // I18N-10: tema claro/escuro (paleta) e ícones do tema Breeze.
        {
            const QPalette originalPalette = QGuiApplication::palette();
            QPalette dark = originalPalette;
            dark.setColor(QPalette::Window, QColor(0x20, 0x20, 0x20));
            dark.setColor(QPalette::Base, QColor(0x10, 0x10, 0x10));
            dark.setColor(QPalette::WindowText, QColor(0xee, 0xee, 0xee));
            dark.setColor(QPalette::Text, QColor(0xee, 0xee, 0xee));
            QGuiApplication::setPalette(dark);
            pump(6);
            check("theme_dark_palette_applied",
                  dialog.color() == QColor(0x20, 0x20, 0x20),
                  dialog.color().name());
            QGuiApplication::setPalette(originalPalette);
            pump(4);
            QIcon::setThemeName(QStringLiteral("breeze"));
            const QStringList iconNames = {QStringLiteral("camera-photo"),
                                           QStringLiteral("configure"),
                                           QStringLiteral("help-contents"),
                                           QStringLiteral("edit-copy")};
            QStringList missingIcons;
            for (const QString &name : iconNames) {
                if (QIcon::fromTheme(name).isNull()) {
                    missingIcons.append(name);
                }
            }
            const bool iconsOk = missingIcons.isEmpty();
            check("theme_breeze_icons_available", iconsOk,
                  QStringLiteral("theme=%1 paths=%2 missing=%3")
                      .arg(QIcon::themeName(), QIcon::themeSearchPaths().join(QStringLiteral(":")),
                           missingIcons.join(QStringLiteral(","))));
        }

        // I18N-12: troca de idioma em runtime (mesmo caminho do Help menu).
        spectacle_qt_i18n_apply_language(QStringLiteral("en"));
        engine->retranslate();
        pump(6);
        const QStringList englishTexts = collectTexts(dialog.overlayRoot());
        const QString englishJoined = englishTexts.join(QStringLiteral("|"));
        spectacle_qt_i18n_apply_language(QStringLiteral("pt_BR"));
        engine->retranslate();
        pump(6);
        const QStringList restoredTexts = collectTexts(dialog.overlayRoot());
        const QString restoredJoined = restoredTexts.join(QStringLiteral("|"));
        check("runtime_language_switch_reloads_texts",
              englishJoined.contains(QStringLiteral("Take a Screenshot:"))
                  && !englishJoined.contains(QStringLiteral("Capturar imagem:"))
                  && restoredJoined.contains(QStringLiteral("Capturar imagem:")),
              QStringLiteral("en_has=%1 en_has_pt=%2 pt_has=%3")
                  .arg(englishJoined.contains(QStringLiteral("Take a Screenshot:")))
                  .arg(englishJoined.contains(QStringLiteral("Capturar imagem:")))
                  .arg(restoredJoined.contains(QStringLiteral("Capturar imagem:"))));

        dialog.close();
        pump(4);
    }

    qInfo().noquote() << "I18N_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
