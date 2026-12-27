#include "pages_selftest.h"

#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QProcess>
#include <QQmlComponent>
#include <QEventLoop>
#include <QTemporaryDir>
#include <QTimer>
#include <QUrl>
#include <QGuiApplication>
#include <QAction>
#include <QApplication>
#include <QComboBox>
#include <QDialog>
#include <QDoubleSpinBox>
#include <QLabel>
#include <QMessageBox>
#include <QPointer>
#include <QWhatsThis>
#include <QWidgetAction>
#include <QWindow>
#include <QWidget>
#include <QMenu>
#include <QMetaObject>
#include <QObject>
#include <QPointF>
#include <QQuickItem>
#include <QQuickWindow>
#include <QQmlEngine>
#include <QQmlContext>
#include <QQmlExpression>
#include <QKeyEvent>
#include <QShortcut>
#include <QQmlIncubationController>
#include <QRectF>
#include <QSizeF>
#include <QString>
#include <QStringList>
#include <QFile>
#include <QEvent>
#include <QColor>
#include <QPalette>
#include <functional>
#include <QVariant>
#include <cmath>

#include <QClipboard>
#include <QCursor>
#include <QWheelEvent>
#include <QTest>
#include <QtTest/qtestmouse.h>

#include "capture_window.h"
#include "core_factory.h"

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

void collectObjects(QObject *root, QList<QObject *> &out)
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

QList<QObject *> allObjects(QObject *root)
{
    QList<QObject *> out;
    collectObjects(root, out);
    return out;
}

int countClass(QObject *root, const QString &needle)
{
    int count = 0;
    for (QObject *child : allObjects(root)) {
        if (QString::fromLatin1(child->metaObject()->className()).contains(needle)) {
            ++count;
        }
    }
    return count;
}

QObject *findFirstClass(QObject *root, const QString &needle)
{
    for (QObject *child : allObjects(root)) {
        if (QString::fromLatin1(child->metaObject()->className()).contains(needle)) {
            return child;
        }
    }
    return nullptr;
}

QStringList collectTexts(QObject *root)
{
    QStringList texts;
    for (QObject *child : allObjects(root)) {
        const QMetaObject *mo = child->metaObject();
        if (mo->indexOfProperty("text") >= 0) {
            const QString text = child->property("text").toString();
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

QObject *findByText(QObject *root, const QString &text, const QString &classNeedle = QString())
{
    QObject *fallback = nullptr;
    for (QObject *child : allObjects(root)) {
        const QMetaObject *mo = child->metaObject();
        if (mo->indexOfProperty("text") < 0) {
            continue;
        }
        if (child->property("text").toString() != text) {
            continue;
        }
        if (classNeedle.isEmpty()
            || QString::fromLatin1(mo->className()).contains(classNeedle)) {
            if (auto *item = qobject_cast<QQuickItem *>(child); item && item->window()) {
                return child;
            }
            if (!fallback) {
                fallback = child;
            }
        }
    }
    return fallback;
}

QObject *findByName(QObject *root, const QString &name)
{
    if (!root) {
        return nullptr;
    }
    if (root->objectName() == name) {
        return root;
    }
    QObject *fallback = nullptr;
    for (QObject *object : root->findChildren<QObject *>()) {
        if (object->objectName() != name) {
            continue;
        }
        if (auto *item = qobject_cast<QQuickItem *>(object); item && item->window()) {
            return object;
        }
        if (!fallback) {
            fallback = object;
        }
    }
    return fallback;
}

QObject *findButtonByText(QObject *root, const QString &text)
{
    QObject *fallback = nullptr;
    for (QObject *object : allObjects(root)) {
        if (object->property("text").toString() != text
            || object->metaObject()->indexOfSignal("clicked()") < 0) {
            continue;
        }
        if (auto *item = qobject_cast<QQuickItem *>(object); item && item->window()) {
            return object;
        }
        if (!fallback) {
            fallback = object;
        }
    }
    return fallback;
}

bool waitUntil(const std::function<bool()> &predicate, int iterations = 200)
{
    for (int i = 0; i < iterations; ++i) {
        if (predicate()) {
            return true;
        }
        pump(1);
    }
    return predicate();
}

QPoint sceneCenter(QObject *object)
{
    auto *item = qobject_cast<QQuickItem *>(object);
    if (!item || !item->window()) {
        return QPoint();
    }
    return item->mapToScene(QPointF(item->width() / 2.0, item->height() / 2.0)).toPoint();
}

void clickObject(QWindow *window, QObject *object)
{
    if (!window || !object) {
        return;
    }
    QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, sceneCenter(object), 5);
}

void clickKeyOnWindow(QWindow *window, int key,
                      Qt::KeyboardModifiers modifiers = Qt::NoModifier)
{
    QKeyEvent press(QEvent::KeyPress, key, modifiers);
    QCoreApplication::sendEvent(window, &press);
    QKeyEvent release(QEvent::KeyRelease, key, modifiers);
    QCoreApplication::sendEvent(window, &release);
}

QVariant evaluateOn(QObject *scope, const QString &expression, bool *ok = nullptr)
{
    if (!scope) {
        if (ok) {
            *ok = false;
        }
        return QVariant();
    }
    QQmlExpression expr(QQmlEngine::contextForObject(scope), scope, expression);
    const QVariant result = expr.evaluate();
    if (ok) {
        *ok = !expr.hasError();
    }
    return result;
}

QVariant attachedProperty(QObject *object, const QString &classNeedle, const char *property)
{
    if (!object) {
        return QVariant();
    }
    for (QObject *child : object->findChildren<QObject *>()) {
        if (QString::fromLatin1(child->metaObject()->className()).contains(classNeedle)) {
            const QVariant value = child->property(property);
            if (value.isValid()) {
                return value;
            }
        }
    }
    return QVariant();
}
}

int spectacle_qt_pages_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "PAGES_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "PAGES_TEST FAIL" << name << "detail=" << detail;
        }
    };

    // ---------------- DialogPage.qml ----------------
    CaptureWindow dialog;
    dialog.resize(760, 560);
    const bool dialogLoaded = dialog.loadDialog();
    check("dialog_load", dialogLoaded);
    if (!dialogLoaded) {
        qInfo().noquote() << "PAGES_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    dialog.show();
    pump();
    QQuickItem *dialogRoot = dialog.overlayRoot();
    QQmlEngine *engine = dialog.engine();
    QObject *settings = engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
    check("dialog_root_and_settings", dialogRoot != nullptr && settings != nullptr,
          QStringLiteral("root=%1 settings=%2").arg(dialogRoot != nullptr).arg(settings != nullptr));
    check("dialog_implicit_size",
          dialogRoot->implicitWidth() > 0 && dialogRoot->implicitHeight() > 0,
          QStringLiteral("%1x%2").arg(dialogRoot->implicitWidth()).arg(dialogRoot->implicitHeight()));
    const QSize dialogImplicitSize{qRound(dialogRoot->implicitWidth()),
                                   qRound(dialogRoot->implicitHeight())};
    check("dialog_fixed_window_size",
          dialog.minimumSize() == dialogImplicitSize && dialog.maximumSize() == dialogImplicitSize
              && dialog.size() == dialogImplicitSize,
          QStringLiteral("min=%1x%2 max=%3x%4 size=%5x%6 implicit=%7x%8")
              .arg(dialog.minimumWidth()).arg(dialog.minimumHeight())
              .arg(dialog.maximumWidth()).arg(dialog.maximumHeight())
              .arg(dialog.width()).arg(dialog.height())
              .arg(dialogImplicitSize.width()).arg(dialogImplicitSize.height()));
    const QColor windowColor = QGuiApplication::palette().color(QPalette::Window);
    check("dialog_palette_window_background", dialog.color() == windowColor,
          dialog.color().name() + QStringLiteral(" != ") + windowColor.name());
    // Tamanho fixo reage a mudanças no tamanho implícito do root.
    dialogRoot->setImplicitWidth(dialogRoot->implicitWidth() + 40);
    pump(2);
    const int grownWidth = qRound(dialogRoot->implicitWidth());
    check("dialog_fixed_size_reacts_to_implicit_width",
          dialog.minimumWidth() == grownWidth && dialog.maximumWidth() == grownWidth,
          QStringLiteral("min=%1 max=%2 expected=%3")
              .arg(dialog.minimumWidth()).arg(dialog.maximumWidth()).arg(grownWidth));
    dialogRoot->setImplicitWidth(dialogRoot->implicitWidth() - 40);
    pump(2);

    const QStringList dialogTexts = collectTexts(dialogRoot);
    check("dialog_headings",
          dialogTexts.contains(QStringLiteral("Take a Screenshot:"))
              && dialogTexts.contains(QStringLiteral("Screenshot")),
          dialogTexts.join(QStringLiteral("|")));
    check("dialog_config_help",
          dialogTexts.contains(QStringLiteral("Configure Spectacle…"))
              && dialogTexts.contains(QStringLiteral("Help")),
          dialogTexts.join(QStringLiteral("|")));
    const QString appTitle = QGuiApplication::applicationDisplayName().isEmpty()
        ? QCoreApplication::applicationName()
        : QGuiApplication::applicationDisplayName();
    check("dialog_window_title_app_name",
          !dialog.title().isEmpty() && dialog.title() == appTitle,
          QStringLiteral("title=[%1] app=[%2]").arg(dialog.title(), appTitle));
    {
        QObject *screenshotGrid = findByName(dialogRoot, QStringLiteral("dialogScreenshotGrid"));
        check("dialog_screenshot_grid_layout",
              screenshotGrid && screenshotGrid->property("columns").toInt() == 2
                  && screenshotGrid->property("rows").toInt() == 2
                  && dialogTexts.contains(QStringLiteral("Take a Screenshot:"))
                  && dialogTexts.contains(QStringLiteral("Options")),
              QStringLiteral("grid=%1 cols=%2 rows=%3")
                  .arg(screenshotGrid != nullptr)
                  .arg(screenshotGrid ? screenshotGrid->property("columns").toInt() : -1)
                  .arg(screenshotGrid ? screenshotGrid->property("rows").toInt() : -1));
    }
    {
        QObject *inlineModel = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("InlineMessageModel"));
        QObject *dialogInline = findByName(dialogRoot, QStringLiteral("dialogInlineMessageList"));
        bool pushed = inlineModel
            && QMetaObject::invokeMethod(inlineModel, "pushMessage", Qt::DirectConnection,
                                         Q_ARG(QString, QStringLiteral("Dialog inline message")),
                                         Q_ARG(QVariant, QVariant()),
                                         Q_ARG(int, 0), Q_ARG(int, 0),
                                         Q_ARG(int, 0), Q_ARG(int, 0));
        pump(6);
        const bool shown = inlineModel && dialogInline
            && dialogInline->property("visible").toBool()
            && dialogInline->property("height").toDouble() > 0
            && collectTexts(dialogRoot).contains(QStringLiteral("Dialog inline message"));
        const qreal listWidth = dialogInline ? dialogInline->property("width").toDouble() : 0;
        const qreal rootWidth = dialogRoot->width();
        if (inlineModel) {
            QMetaObject::invokeMethod(inlineModel, "clear", Qt::DirectConnection);
        }
        const bool cleared = !inlineModel || !dialogInline
            || waitUntil([&]() { return !dialogInline->property("visible").toBool(); }, 60);
        check("dialog_inline_message_list_header",
              pushed && shown && cleared && std::abs(listWidth - rootWidth) < 1.5,
              QStringLiteral("pushed=%1 shown=%2 cleared=%3 width=%4 root=%5")
                  .arg(pushed).arg(shown).arg(cleared).arg(listWidth).arg(rootWidth));
    }
    check("dialog_checkbox_texts",
          dialogTexts.contains(QStringLiteral("Include mouse pointer"))
              && dialogTexts.contains(QStringLiteral("Include window titlebar and borders"))
              && dialogTexts.contains(QStringLiteral("Include window shadow"))
              && dialogTexts.contains(QStringLiteral("Quit after manual Save or Copy"))
              && dialogTexts.contains(QStringLiteral("Capture on click"))
              && dialogTexts.contains(QStringLiteral("Delay:")),
          dialogTexts.join(QStringLiteral("|")));
    {
        QObject *pointer = findByText(dialogRoot, QStringLiteral("Include mouse pointer"), QStringLiteral("CheckBox"));
        QObject *decorations = findByText(dialogRoot, QStringLiteral("Include window titlebar and borders"), QStringLiteral("CheckBox"));
        QObject *shadow = findByText(dialogRoot, QStringLiteral("Include window shadow"), QStringLiteral("CheckBox"));
        QObject *quit = findByText(dialogRoot, QStringLiteral("Quit after manual Save or Copy"), QStringLiteral("CheckBox"));
        QObject *onClick = findByText(dialogRoot, QStringLiteral("Capture on click"), QStringLiteral("CheckBox"));
        const QStringList tips = {
            attachedProperty(pointer, QStringLiteral("ToolTip"), "text").toString(),
            attachedProperty(decorations, QStringLiteral("ToolTip"), "text").toString(),
            attachedProperty(shadow, QStringLiteral("ToolTip"), "text").toString(),
            attachedProperty(quit, QStringLiteral("ToolTip"), "text").toString(),
            attachedProperty(onClick, QStringLiteral("ToolTip"), "text").toString(),
        };
        bool allTips = true;
        for (const QString &tip : tips) {
            allTips = allTips && !tip.isEmpty();
        }
        check("dialog_capture_checkbox_tooltips", allTips && pointer && decorations && shadow && quit && onClick,
              tips.join(QStringLiteral("|")));
    }
    const QStringList modeLabels = {
        QStringLiteral("Rectangular Region"),
        QStringLiteral("All Screens"),
        QStringLiteral("Current Screen"),
        QStringLiteral("Active Window"),
        QStringLiteral("Window Under Cursor"),
    };
    bool allModesShown = true;
    for (const QString &label : modeLabels) {
        allModesShown = allModesShown && dialogTexts.contains(label);
    }
    check("dialog_capture_mode_rows_shown", allModesShown, dialogTexts.join(QStringLiteral("|")));
    check("dialog_capture_mode_buttons",
          countClass(dialogRoot, QStringLiteral("DelayButton")) == 5,
          QString::number(countClass(dialogRoot, QStringLiteral("DelayButton"))));
    {
        QObject *firstMode = findFirstClass(dialogRoot, QStringLiteral("DelayButton"));
        const QString modeTip = attachedProperty(firstMode, QStringLiteral("ToolTip"), "text").toString();
        check("dialog_capture_mode_shortcuts_tooltip",
              firstMode && !modeTip.isEmpty() && modeTip.contains(QStringLiteral("Print")),
              modeTip);
    }
    check("dialog_delay_spinbox",
          countClass(dialogRoot, QStringLiteral("DelaySpinBox")) == 1,
          QString::number(countClass(dialogRoot, QStringLiteral("DelaySpinBox"))));

    // Binding Settings -> UI (checkboxes e DelaySpinBox).
    QObject *pointerCheck = findByText(dialogRoot, QStringLiteral("Include mouse pointer"), QStringLiteral("CheckBox"));
    check("dialog_pointer_checkbox_found", pointerCheck != nullptr);
    settings->setProperty("includePointer", true);
    pump(2);
    check("dialog_settings_to_checkbox",
          pointerCheck && pointerCheck->property("checked").toBool(),
          pointerCheck ? pointerCheck->property("checked").toString() : QStringLiteral("missing"));
    settings->setProperty("includePointer", false);
    pump(2);
    check("dialog_settings_to_checkbox_unchecked",
          pointerCheck && !pointerCheck->property("checked").toBool(),
          pointerCheck ? pointerCheck->property("checked").toString() : QStringLiteral("missing"));
    QObject *delaySpin = findFirstClass(dialogRoot, QStringLiteral("DelaySpinBox"));
    settings->setProperty("captureDelay", 1.5);
    pump(2);
    check("dialog_capture_delay_binding",
          delaySpin && delaySpin->property("value").toInt() == 150,
          delaySpin ? delaySpin->property("value").toString() : QStringLiteral("missing"));
    settings->setProperty("captureDelay", 0.0);
    pump(2);
    {
        QObject *decorationsCheck = findByText(dialogRoot,
            QStringLiteral("Include window titlebar and borders"), QStringLiteral("CheckBox"));
        QObject *shadowCheck = findByText(dialogRoot,
            QStringLiteral("Include window shadow"), QStringLiteral("CheckBox"));
        QObject *quitCheck = findByText(dialogRoot,
            QStringLiteral("Quit after manual Save or Copy"), QStringLiteral("CheckBox"));
        settings->setProperty("includeDecorations", false);
        settings->setProperty("includeShadow", true);
        pump(3);
        const bool decorationsOff = decorationsCheck && !decorationsCheck->property("checked").toBool()
            && shadowCheck && !shadowCheck->property("enabled").toBool();
        settings->setProperty("includeDecorations", true);
        settings->setProperty("includeShadow", false);
        pump(3);
        const bool decorationsOn = decorationsCheck && decorationsCheck->property("checked").toBool()
            && shadowCheck && shadowCheck->property("enabled").toBool()
            && !shadowCheck->property("checked").toBool();
        bool toggledQuit = false;
        if (quitCheck) {
            clickObject(&dialog, quitCheck);
            pump(3);
            toggledQuit = settings->property("quitAfterSaveCopyExport").toBool();
            if (toggledQuit) {
                clickObject(&dialog, quitCheck);
                pump(3);
            }
        }
        settings->setProperty("includeShadow", true);
        settings->setProperty("quitAfterSaveCopyExport", false);
        pump(2);
        check("dialog_capture_settings_bindings",
              decorationsOff && decorationsOn && toggledQuit
                  && !settings->property("quitAfterSaveCopyExport").toBool(),
              QStringLiteral("off=%1 on=%2 quitToggle=%3")
                  .arg(decorationsOff).arg(decorationsOn).arg(toggledQuit));
    }
    {
        QObject *delayBox = findByName(dialogRoot, QStringLiteral("delaySpinBox"));
        bool noDelayOk = false;
        bool oneSecondOk = false;
        bool decimalOk = false;
        const QString noDelay = evaluateOn(delayBox, QStringLiteral("getDisplayText(0)"), &noDelayOk).toString();
        const QString oneSecond = evaluateOn(delayBox, QStringLiteral("getDisplayText(100)"), &oneSecondOk).toString();
        const QString decimal = evaluateOn(delayBox, QStringLiteral("getDisplayText(150)"), &decimalOk).toString();
        settings->setProperty("captureOnClick", true);
        pump(3);
        const bool disabledOnClick = delayBox && !delayBox->property("enabled").toBool();
        settings->setProperty("captureOnClick", false);
        settings->setProperty("captureDelay", 1.5);
        pump(3);
        const bool bound = delayBox && delayBox->property("value").toInt() == 150;
        settings->setProperty("captureDelay", 0.0);
        pump(2);
        QObject *validator = delayBox ? delayBox->property("validator").value<QObject *>() : nullptr;
        const bool validatorOk = validator
            && validator->property("bottom").toDouble() == 0.0
            && validator->property("top").toDouble() == 99.0
            && validator->property("decimals").toInt() == 2;
        check("dialog_delay_spinbox_contract",
              delayBox && delayBox->property("from").toInt() == 0
                  && delayBox->property("to").toInt() == 9900
                  && delayBox->property("stepSize").toInt() == 100
                  && validatorOk
                  && noDelayOk && noDelay == QStringLiteral("No Delay")
                  && oneSecondOk && oneSecond == QStringLiteral("1 second")
                  && decimalOk && decimal == QStringLiteral("1.5 seconds")
                  && disabledOnClick && bound,
              QStringLiteral("noDelay=[%1] one=[%2] decimal=[%3] disabled=%4 bound=%5 validator=%6")
                  .arg(noDelay, oneSecond, decimal).arg(disabledOnClick).arg(bound)
                  .arg(validatorOk));
    }
    {
        QObject *configureButton = findByName(dialogRoot, QStringLiteral("dialogConfigureButton"));
        QObject *helpButton = findByName(dialogRoot, QStringLiteral("dialogHelpButton"));
        clickObject(&dialog, configureButton);
        pump(8);
        QWindow *prefsWindow = nullptr;
        for (QWindow *top : QGuiApplication::topLevelWindows()) {
            if (top != &dialog && top->isVisible()
                && top->title().contains(QStringLiteral("Configure Spectacle"))) {
                prefsWindow = top;
            }
        }
        if (prefsWindow) {
            prefsWindow->close();
            pump(3);
        }
        QObject *helpMenu = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("HelpMenu"));
        clickObject(&dialog, helpButton);
        pump(8);
        const bool helpVisible = helpMenu && helpMenu->property("visible").toBool();
        if (QMenu *menu = helpMenu ? findSpectacleMenu(helpMenu) : nullptr) {
            menu->hide();
        }
        if (helpMenu) {
            helpMenu->setProperty("visible", false);
        }
        pump(3);
        check("dialog_config_help_buttons_open",
              configureButton && helpButton && prefsWindow != nullptr
                  && helpMenu && helpVisible,
              QStringLiteral("configure=%1 help=%2 prefs=%3 helpVisible=%4")
                  .arg(configureButton != nullptr).arg(helpButton != nullptr)
                  .arg(prefsWindow != nullptr).arg(helpVisible));
    }

    {
        QObject *dragHandler = findByName(dialogRoot, QStringLiteral("dialogDragHandler"));
        bool moveCallable = false;
        const bool moveInvoked = QMetaObject::invokeMethod(&dialog, "startSystemMove",
                                                           Qt::DirectConnection,
                                                           Q_RETURN_ARG(bool, moveCallable));
        check("dialog_window_drag_handler",
              dragHandler && dragHandler->property("acceptedButtons").isValid()
                  && moveInvoked,
              QStringLiteral("handler=%1 accepted=%2 moveInvoked=%3")
                  .arg(dragHandler != nullptr)
                  .arg(dragHandler ? dragHandler->property("acceptedButtons").toString() : QStringLiteral("?"))
                  .arg(moveInvoked));
    }
    {
        QObject *dialogCore = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
        if (dialogCore) {
            settings->setProperty("captureMode", 0); // Rectangular Region
            dialogCore->setProperty("captureTimeRemaining", 2500);
            dialogCore->setProperty("captureProgress", 0.5);
            pump(5);
            QObject *delayButton = nullptr;
            for (QObject *object : allObjects(dialogRoot)) {
                if (QString::fromLatin1(object->metaObject()->className())
                        .contains(QStringLiteral("DelayButton"))) {
                    delayButton = object;
                    break;
                }
            }
            const QString cancelText = delayButton ? delayButton->property("text").toString() : QString();
            bool iconOk = false;
            const QString cancelIcon = evaluateOn(delayButton, QStringLiteral("icon.name"), &iconOk).toString();
            const bool progressOk = delayButton
                && std::abs(delayButton->property("progress").toDouble() - 0.5) < 0.01;
            const bool textOk = cancelText == QStringLiteral("Cancel (3 seconds)");
            if (delayButton) {
                QMetaObject::invokeMethod(delayButton, "clicked", Qt::DirectConnection);
            }
            pump(3);
            dialogCore->setProperty("captureTimeRemaining", 0);
            dialogCore->setProperty("captureProgress", 0.0);
            pump(3);
            check("dialog_capture_mode_cancel_delay",
                  delayButton && textOk && progressOk
                      && iconOk && cancelIcon == QStringLiteral("dialog-cancel"),
                  QStringLiteral("text=[%1] progress=%2 icon=[%3] iconOk=%4")
                      .arg(cancelText)
                      .arg(delayButton ? delayButton->property("progress").toDouble() : -1.0)
                      .arg(cancelIcon).arg(iconOk));
        }
    }
    {
        clickKeyOnWindow(&dialog, Qt::Key_Comma,
                         Qt::ControlModifier | Qt::ShiftModifier);
        pump(8);
        QWindow *prefsWindow = nullptr;
        for (QWindow *top : QGuiApplication::topLevelWindows()) {
            if (top != &dialog && top->isVisible()
                && top->title().contains(QStringLiteral("Configure Spectacle"))) {
                prefsWindow = top;
            }
        }
        check("dialog_preferences_shortcut_opens_dialog", prefsWindow != nullptr,
              prefsWindow ? prefsWindow->title() : QStringLiteral("missing"));
        if (prefsWindow) {
            prefsWindow->close();
            pump(3);
        }
    }

    // Binding ImagePlatform.supportedShutterModes -> CaptureSettingsColumn.
    QObject *imagePlatform = engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ImagePlatform"));
    check("dialog_image_platform_singleton", imagePlatform != nullptr);
    QObject *onClickCheck = findByText(dialogRoot, QStringLiteral("Capture on click"), QStringLiteral("CheckBox"));
    check("dialog_on_click_visible_with_both_shutters",
          onClickCheck && onClickCheck->property("visible").toBool(),
          onClickCheck ? onClickCheck->property("visible").toString() : QStringLiteral("missing"));
    if (imagePlatform) {
        QMetaObject::invokeMethod(imagePlatform, "setFakeModes", Q_ARG(int, 79), Q_ARG(int, 1));
        pump(2);
        check("dialog_on_click_hidden_without_on_click_shutter",
              onClickCheck && !onClickCheck->property("visible").toBool(),
              onClickCheck ? onClickCheck->property("visible").toString() : QStringLiteral("missing"));
        QMetaObject::invokeMethod(imagePlatform, "setFakeModes", Q_ARG(int, 79), Q_ARG(int, 3));
        pump(2);
        check("dialog_on_click_visible_restored",
              onClickCheck && onClickCheck->property("visible").toBool(),
              onClickCheck ? onClickCheck->property("visible").toString() : QStringLiteral("missing"));
    }

    // Aba Gravação: encontra a NavigationTabBar e troca currentIndex para 1.
    QObject *tabBar = nullptr;
    for (QObject *child : dialogRoot->findChildren<QObject *>()) {
        const QMetaObject *mo = child->metaObject();
        if (mo->indexOfProperty("currentIndex") >= 0 && mo->indexOfProperty("count") >= 0
            && QString::fromLatin1(mo->className()).contains(QStringLiteral("TabBar"))) {
            tabBar = child;
            break;
        }
    }
    check("dialog_navigation_tab_bar", tabBar != nullptr);
    if (tabBar) {
        auto tabAction = [&](const QString &name) -> QObject * {
            const QVariantList actions = tabBar->property("actions").toList();
            for (const QVariant &value : actions) {
                if (QObject *action = value.value<QObject *>()) {
                    if (action->objectName() == name) {
                        return action;
                    }
                }
            }
            return findByName(tabBar, name);
        };
        QObject *screenshotTab = tabAction(QStringLiteral("screenshotTabAction"));
        QObject *recordingTab = tabAction(QStringLiteral("recordingTabAction"));
        auto iconName = [](QObject *action) -> QString {
            if (!action) {
                return QString();
            }
            bool ok = false;
            const QString name = evaluateOn(action, QStringLiteral("icon.name"), &ok).toString();
            return ok ? name : QString();
        };
        check("dialog_tabs_text_icon_checked",
              screenshotTab && recordingTab
                  && screenshotTab->property("text").toString() == QStringLiteral("Screenshot")
                  && screenshotTab->property("checked").toBool()
                  && iconName(screenshotTab) == QStringLiteral("camera-photo")
                  && recordingTab->property("text").toString() == QStringLiteral("Recording")
                  && !recordingTab->property("checked").toBool()
                  && iconName(recordingTab) == QStringLiteral("camera-video"),
              QStringLiteral("shot=[%1/%2/%3] rec=[%4/%5/%6]")
                  .arg(screenshotTab ? screenshotTab->property("text").toString() : QStringLiteral("?"),
                       screenshotTab ? screenshotTab->property("checked").toString() : QStringLiteral("?"),
                       iconName(screenshotTab),
                       recordingTab ? recordingTab->property("text").toString() : QStringLiteral("?"),
                       recordingTab ? recordingTab->property("checked").toString() : QStringLiteral("?"),
                       iconName(recordingTab)));
        QObject *dialogCore = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
        QObject *videoPlatform = dialogCore
            ? dialogCore->property("videoPlatform").value<QObject *>() : nullptr;
        bool tabDisabledWithoutModes = false;
        if (videoPlatform && recordingTab) {
            QMetaObject::invokeMethod(videoPlatform, "setFakeModes",
                                      Q_ARG(int, 0), Q_ARG(int, 15));
            pump(4);
            tabDisabledWithoutModes =
                !recordingTab->property("enabled").toBool()
                && recordingTab->property("tooltip").toString().contains(
                    QStringLiteral("not supported on the current platform"));
            QMetaObject::invokeMethod(videoPlatform, "setFakeModes",
                                      Q_ARG(int, 7), Q_ARG(int, 15));
            pump(4);
        }
        check("dialog_recording_tab_disabled_without_support",
              tabDisabledWithoutModes && recordingTab && recordingTab->property("enabled").toBool(),
              QStringLiteral("disabled=%1 enabled=%2 tooltip=[%3]")
                  .arg(tabDisabledWithoutModes)
                  .arg(recordingTab ? recordingTab->property("enabled").toString() : QStringLiteral("?"))
                  .arg(recordingTab ? recordingTab->property("tooltip").toString() : QString()));
        tabBar->setProperty("currentIndex", 1);
        pump(6);
        check("dialog_recording_tab_checked_after_switch",
              recordingTab && recordingTab->property("checked").toBool()
                  && screenshotTab && !screenshotTab->property("checked").toBool(),
              QStringLiteral("shot=%1 rec=%2")
                  .arg(screenshotTab ? screenshotTab->property("checked").toString() : QStringLiteral("?"))
                  .arg(recordingTab ? recordingTab->property("checked").toString() : QStringLiteral("?")));
        const QStringList recordingTexts = collectTexts(dialogRoot);
        check("dialog_recording_tab_texts",
              recordingTexts.contains(QStringLiteral("Make a Recording:"))
                  && recordingTexts.contains(QStringLiteral("Options"))
                  && recordingTexts.contains(QStringLiteral("Record system audio"))
                  && recordingTexts.contains(QStringLiteral("Record microphone")),
              recordingTexts.join(QStringLiteral("|")));
        check("dialog_recording_mode_buttons",
              countClass(dialogRoot, QStringLiteral("RecordingModeButtonsColumn")) >= 1
                  && recordingTexts.contains(QStringLiteral("Rectangular Region"))
                  && recordingTexts.contains(QStringLiteral("Full Screen"))
                  && recordingTexts.contains(QStringLiteral("Window")),
              recordingTexts.join(QStringLiteral("|")));
        QObject *sysAudio = findByText(dialogRoot, QStringLiteral("Record system audio"), QStringLiteral("CheckBox"));
        check("dialog_audio_supported_for_webm",
              sysAudio && sysAudio->property("enabled").toBool(),
              sysAudio ? sysAudio->property("enabled").toString() : QStringLiteral("missing"));
        QObject *audioMic = findByText(dialogRoot, QStringLiteral("Record microphone"), QStringLiteral("CheckBox"));
        const QString audioTip = attachedProperty(sysAudio, QStringLiteral("ToolTip"), "text").toString();
        const QString micTip = attachedProperty(audioMic, QStringLiteral("ToolTip"), "text").toString();
        const QString recPointerTip = attachedProperty(
            findByText(dialogRoot, QStringLiteral("Include mouse pointer"), QStringLiteral("CheckBox")),
            QStringLiteral("ToolTip"), "text").toString();
        check("dialog_recording_settings_tooltips",
              !audioTip.isEmpty() && !micTip.isEmpty() && !recPointerTip.isEmpty(),
              QStringLiteral("sys=[%1] mic=[%2] pointer=[%3]").arg(audioTip, micTip, recPointerTip));
        settings->setProperty("preferredVideoFormat", 4); // WebP
        pump(2);
        check("dialog_audio_disabled_for_webp",
              sysAudio && !sysAudio->property("enabled").toBool(),
              sysAudio ? sysAudio->property("enabled").toString() : QStringLiteral("missing"));
        const QString sysDescription = attachedProperty(sysAudio, QStringLiteral("Accessible"), "description").toString();
        const QString micDescription = attachedProperty(audioMic, QStringLiteral("Accessible"), "description").toString();
        check("dialog_audio_disabled_accessible_description",
              sysDescription == QStringLiteral("The selected video format does not support audio.")
                  && micDescription == sysDescription,
              QStringLiteral("sys=[%1] mic=[%2]").arg(sysDescription, micDescription));
        QObject *audioMessage = findFirstClass(dialogRoot, QStringLiteral("InlineMessage"));
        check("dialog_audio_unsupported_message_visible",
              audioMessage && audioMessage->property("visible").toBool(),
              audioMessage ? audioMessage->property("visible").toString() : QStringLiteral("missing"));
        settings->setProperty("preferredVideoFormat", 1); // WebM
        pump(2);
        const QString sysDescriptionEnabled = attachedProperty(sysAudio, QStringLiteral("Accessible"), "description").toString();
        const QString micDescriptionEnabled = attachedProperty(audioMic, QStringLiteral("Accessible"), "description").toString();
        check("dialog_audio_restored",
              sysAudio && sysAudio->property("enabled").toBool()
                  && audioMessage && !audioMessage->property("visible").toBool()
                  && sysDescriptionEnabled.isEmpty() && micDescriptionEnabled.isEmpty(),
              QStringLiteral("enabled=%1 msgVisible=%2 desc=[%3]/[%4]")
                  .arg(sysAudio ? sysAudio->property("enabled").toString() : QStringLiteral("?"))
                  .arg(audioMessage ? audioMessage->property("visible").toString() : QStringLiteral("?"))
                  .arg(sysDescriptionEnabled, micDescriptionEnabled));
        QObject *recordingGrid = findByName(dialogRoot, QStringLiteral("dialogRecordingGrid"));
        check("dialog_recording_grid_layout",
              recordingGrid && recordingGrid->property("columns").toInt() == 2
                  && recordingGrid->property("rows").toInt() == 2,
              QStringLiteral("grid=%1 cols=%2 rows=%3")
                  .arg(recordingGrid != nullptr)
                  .arg(recordingGrid ? recordingGrid->property("columns").toInt() : -1)
                  .arg(recordingGrid ? recordingGrid->property("rows").toInt() : -1));
        QObject *videoPointer = findByText(dialogRoot,
            QStringLiteral("Include mouse pointer"), QStringLiteral("CheckBox"));
        QObject *microphone = findByText(dialogRoot,
            QStringLiteral("Record microphone"), QStringLiteral("CheckBox"));
        settings->setProperty("videoIncludePointer", true);
        settings->setProperty("videoRecordSystemAudio", true);
        settings->setProperty("videoRecordMicrophone", true);
        pump(3);
        const bool recordingSettingsChecked = videoPointer && videoPointer->property("checked").toBool()
            && sysAudio && sysAudio->property("checked").toBool()
            && microphone && microphone->property("checked").toBool();
        bool recordingSettingsToggled = false;
        if (videoPointer) {
            clickObject(&dialog, videoPointer);
            pump(3);
            recordingSettingsToggled = !settings->property("videoIncludePointer").toBool();
        }
        settings->setProperty("videoIncludePointer", false);
        settings->setProperty("videoRecordSystemAudio", false);
        settings->setProperty("videoRecordMicrophone", false);
        pump(2);
        check("dialog_recording_settings_bindings",
              recordingSettingsChecked && recordingSettingsToggled
                  && !settings->property("videoIncludePointer").toBool()
                  && !settings->property("videoRecordSystemAudio").toBool()
                  && !settings->property("videoRecordMicrophone").toBool(),
              QStringLiteral("checked=%1 toggled=%2")
                  .arg(recordingSettingsChecked).arg(recordingSettingsToggled));
    }
    dialog.close();
    pump(2);

    // ---------------- ViewerPage.qml ----------------
    CaptureWindow viewer;
    viewer.resize(820, 620);
    const bool viewerLoaded = viewer.loadViewer();
    check("viewer_load", viewerLoaded);
    if (!viewerLoaded) {
        qInfo().noquote() << "PAGES_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    viewer.show();
    pump(8);
    QQuickItem *viewerRoot = viewer.overlayRoot();
    QQmlEngine *vEngine = viewer.engine();
    QObject *vCore = vEngine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
    QObject *document = vCore ? vCore->property("annotationDocument").value<QObject *>() : nullptr;
    check("viewer_root_and_document", viewerRoot != nullptr && document != nullptr);
    const QRectF canvasRect = document ? document->property("canvasRect").toRectF() : QRectF();
    check("viewer_fake_image_loaded",
          std::abs(canvasRect.width() - 640.0) < 0.5 && std::abs(canvasRect.height() - 400.0) < 0.5,
          QStringLiteral("%1x%2").arg(canvasRect.width()).arg(canvasRect.height()));
    check("viewer_initial_state_normal",
          viewerRoot->property("state").toString() == QStringLiteral("normal"),
          viewerRoot->property("state").toString());
    check("viewer_minimum_size",
          viewerRoot->property("minimumWidth").toDouble() > 0
              && viewerRoot->property("minimumHeight").toDouble() > 0,
          QStringLiteral("%1x%2")
              .arg(viewerRoot->property("minimumWidth").toDouble())
              .arg(viewerRoot->property("minimumHeight").toDouble()));
    const QSize viewerMinSize{qRound(viewerRoot->property("minimumWidth").toDouble()),
                              qRound(viewerRoot->property("minimumHeight").toDouble())};
    check("viewer_minimum_size_applied", viewer.minimumSize() == viewerMinSize,
          QStringLiteral("window=%1x%2 root=%3x%4")
              .arg(viewer.minimumWidth()).arg(viewer.minimumHeight())
              .arg(viewerMinSize.width()).arg(viewerMinSize.height()));
    const QColor baseColor = QGuiApplication::palette().color(QPalette::Base);
    check("viewer_palette_base_background", viewer.color() == baseColor,
          viewer.color().name() + QStringLiteral(" != ") + baseColor.name());
    const QPalette originalPalette = QGuiApplication::palette();
    QPalette customPalette = originalPalette;
    customPalette.setColor(QPalette::Base, QColor(0x12, 0x34, 0x56));
    QGuiApplication::setPalette(customPalette);
    QEvent paletteEvent(QEvent::ApplicationPaletteChange);
    QCoreApplication::sendEvent(&viewer, &paletteEvent);
    check("viewer_palette_updates_on_change",
          viewer.color() == customPalette.color(QPalette::Base),
          viewer.color().name() + QStringLiteral(" != ") + customPalette.color(QPalette::Base).name());
    QGuiApplication::setPalette(originalPalette);
    QCoreApplication::sendEvent(&viewer, &paletteEvent);
    pump(2);
    check("viewer_screenshot_view_loaded",
          countClass(viewerRoot, QStringLiteral("ScreenshotView")) >= 1
              && countClass(viewerRoot, QStringLiteral("AnnotationEditor")) >= 1
              && countClass(viewerRoot, QStringLiteral("CropTool")) >= 1,
          QStringLiteral("ScreenshotView=%1 AnnotationEditor=%2 CropTool=%3")
              .arg(countClass(viewerRoot, QStringLiteral("ScreenshotView")))
              .arg(countClass(viewerRoot, QStringLiteral("AnnotationEditor")))
              .arg(countClass(viewerRoot, QStringLiteral("CropTool"))));
    check("viewer_inline_message_list", countClass(viewerRoot, QStringLiteral("InlineMessageList")) >= 1,
          QString::number(countClass(viewerRoot, QStringLiteral("InlineMessageList"))));
    const QStringList viewerTexts = collectTexts(viewerRoot);
    check("viewer_action_texts",
          viewerTexts.contains(QStringLiteral("Save"))
              && viewerTexts.contains(QStringLiteral("Save As…"))
              && viewerTexts.contains(QStringLiteral("Copy"))
              && viewerTexts.contains(QStringLiteral("Copy Location"))
              && viewerTexts.contains(QStringLiteral("Edit…"))
              && viewerTexts.contains(QStringLiteral("Export")),
          viewerTexts.join(QStringLiteral("|")));
    QObject *screenshotView = findFirstClass(viewerRoot, QStringLiteral("ScreenshotView"));
    const double fitZoom = screenshotView ? screenshotView->property("fitZoom").toDouble() : 0.0;
    const double minZoom = screenshotView ? screenshotView->property("minZoom").toDouble() : 0.0;
    const double maxZoom = screenshotView ? screenshotView->property("maxZoom").toDouble() : 0.0;
    const double currentZoom = screenshotView ? screenshotView->property("currentZoom").toDouble() : 0.0;
    check("viewer_zoom_bindings",
          screenshotView && fitZoom > 0 && minZoom > 0 && maxZoom >= 1.0 && currentZoom > 0,
          QStringLiteral("fit=%1 min=%2 max=%3 cur=%4").arg(fitZoom).arg(minZoom).arg(maxZoom).arg(currentZoom));
    check("viewer_normal_fit_zoom",
          std::abs(currentZoom - fitZoom) < 0.05,
          QStringLiteral("current=%1 fit=%2").arg(currentZoom).arg(fitZoom));
    {
        QObject *undoLoader = findByName(viewerRoot, QStringLiteral("viewerHeaderUndoRedoLoader"));
        const bool hidden = waitUntil([&]() {
            return undoLoader && undoLoader->property("state").toString() == QStringLiteral("inactive")
                && countClass(viewerRoot, QStringLiteral("UndoRedoGroup")) == 0;
        }, 100);
        check("viewer_undo_redo_hidden_normal",
              hidden && countClass(viewerRoot, QStringLiteral("UndoRedoGroup")) == 0,
              QStringLiteral("state=%1 count=%2")
                  .arg(undoLoader ? undoLoader->property("state").toString() : QStringLiteral("?"))
                  .arg(countClass(viewerRoot, QStringLiteral("UndoRedoGroup"))));
    }
    {
        auto *mouseArea = qobject_cast<QQuickItem *>(
            findByName(viewerRoot, QStringLiteral("viewerScreenshotMouseArea")));
        const int openShape = mouseArea ? int(mouseArea->cursor().shape()) : -1;
        const QPoint center(viewer.width() / 2, viewer.height() / 2);
        if (mouseArea && mouseArea->isEnabled()) {
            QTest::mousePress(&viewer, Qt::LeftButton, Qt::NoModifier, center, 5);
            pump(3);
        }
        const int pressedShape = mouseArea ? int(mouseArea->cursor().shape()) : -1;
        if (mouseArea && mouseArea->isEnabled()) {
            QTest::mouseRelease(&viewer, Qt::LeftButton, Qt::NoModifier, center, 5);
            pump(3);
        }
        const int releasedShape = mouseArea ? int(mouseArea->cursor().shape()) : -1;
        check("viewer_drag_mousearea_cursor_shapes",
              mouseArea && mouseArea->isEnabled()
                  && openShape == int(Qt::OpenHandCursor)
                  && pressedShape == int(Qt::ClosedHandCursor)
                  && releasedShape == int(Qt::OpenHandCursor),
              QStringLiteral("enabled=%1 open=%2 pressed=%3 released=%4")
                  .arg(mouseArea ? mouseArea->isEnabled() : false)
                  .arg(openShape).arg(pressedShape).arg(releasedShape));
    }

    {
        QObject *header = findByName(viewerRoot, QStringLiteral("viewerHeader"));
        QObject *headerButtons = findByName(viewerRoot, QStringLiteral("viewerHeaderButtons"));
        QObject *headerSeparator = findByName(viewerRoot, QStringLiteral("viewerHeaderSeparator"));
        check("viewer_header_toolbar_button_grid",
              header && headerButtons
                  && headerButtons->property("animationsEnabled").toBool()
                  && headerSeparator && headerSeparator->property("visible").toBool(),
              QStringLiteral("header=%1 buttons=%2 animations=%3 sep=%4")
                  .arg(header != nullptr).arg(headerButtons != nullptr)
                  .arg(headerButtons ? headerButtons->property("animationsEnabled").toString() : QStringLiteral("?"))
                  .arg(headerSeparator != nullptr));
        QObject *saveButton = findButtonByText(viewerRoot, QStringLiteral("Save"));
        QObject *saveAsButton = findButtonByText(viewerRoot, QStringLiteral("Save As…"));
        QObject *copyButton = findButtonByText(viewerRoot, QStringLiteral("Copy"));
        QObject *ocrButton = findButtonByText(viewerRoot, QStringLiteral("Extract Text"));
        QObject *copyLocationButton = findButtonByText(viewerRoot, QStringLiteral("Copy Location"));
        QObject *editButton = findButtonByText(viewerRoot, QStringLiteral("Edit…"));
        QObject *exportButton = findButtonByText(viewerRoot, QStringLiteral("Export"));
        QObject *newScreenshotButton = findButtonByText(viewerRoot, QStringLiteral("New Screenshot"));
        QObject *newRecordingButton = findButtonByText(viewerRoot, QStringLiteral("New Recording"));
        QObject *optionsButton = findButtonByText(viewerRoot, QStringLiteral("Options"));
        const bool ocrAvailable = vCore && vCore->property("ocrAvailable").toBool();
        QObject *vVideoPlatform = vCore ? vCore->property("videoPlatform").value<QObject *>() : nullptr;
        const bool recordingSupported = vVideoPlatform
            && vVideoPlatform->property("supportedRecordingModes").toInt() != 0;
        check("viewer_image_actions_visibility",
              saveButton && saveButton->property("visible").toBool()
                  && saveAsButton && saveAsButton->property("visible").toBool()
                  && saveAsButton->property("display").toInt() == 0 // IconOnly
                  && copyButton && copyButton->property("visible").toBool()
                  && ocrButton && ocrButton->property("visible").toBool() == ocrAvailable
                  && copyLocationButton && !copyLocationButton->property("visible").toBool()
                  && editButton && editButton->property("visible").toBool()
                  && editButton->property("checkable").toBool()
                  && exportButton && exportButton->property("visible").toBool()
                  && newScreenshotButton && newScreenshotButton->property("visible").toBool()
                  && newRecordingButton && newRecordingButton->property("visible").toBool()
                  && newRecordingButton->property("enabled").toBool() == recordingSupported
                  && optionsButton && optionsButton->property("visible").toBool(),
              QStringLiteral("save=%1/%2 saveAs=%3/%4 copy=%5 ocr=%6/%7 ocrAvail=%8 copyLoc=%9 edit=%10/%11 export=%12 menus=%13/%14/%15 recEnabled=%16")
                  .arg(saveButton != nullptr)
                  .arg(saveButton ? saveButton->property("visible").toBool() : false)
                  .arg(saveAsButton != nullptr)
                  .arg(saveAsButton ? saveAsButton->property("display").toInt() : -1)
                  .arg(copyButton ? copyButton->property("visible").toBool() : false)
                  .arg(ocrButton != nullptr)
                  .arg(ocrButton ? ocrButton->property("visible").toBool() : false)
                  .arg(ocrAvailable)
                  .arg(copyLocationButton ? copyLocationButton->property("visible").toBool() : false)
                  .arg(editButton != nullptr)
                  .arg(editButton ? editButton->property("visible").toBool() : false)
                  .arg(exportButton ? exportButton->property("visible").toBool() : false)
                  .arg(newScreenshotButton != nullptr)
                  .arg(newRecordingButton != nullptr)
                  .arg(optionsButton != nullptr)
                  .arg(newRecordingButton ? newRecordingButton->property("enabled").toBool() : false));
        QObject *ocrAction = ocrButton ? ocrButton->property("action").value<QObject *>() : nullptr;
        const int ocrStatus = vCore ? vCore->property("ocrStatus").toInt() : 0;
        const bool ocrActionEnabled = ocrAction && ocrAction->property("enabled").toBool();
        const bool ocrExpected = ocrAvailable && ocrStatus != 1;
        check("viewer_image_actions_enabled",
              saveButton && saveButton->property("display").toInt() == 0
                  && saveButton->property("enabled").toBool()
                  && copyButton && copyButton->property("enabled").toBool()
                  && exportButton && exportButton->property("enabled").toBool()
                  && editButton && editButton->property("enabled").toBool()
                  && !editButton->property("checked").toBool()
                  && ocrActionEnabled == ocrExpected,
              QStringLiteral("save=%1/%2 copy=%3 export=%4 edit=%5/%6 ocr=%7 expected=%8 status=%9")
                  .arg(saveButton ? saveButton->property("display").toInt() : -1)
                  .arg(saveButton ? saveButton->property("enabled").toBool() : false)
                  .arg(copyButton ? copyButton->property("enabled").toBool() : false)
                  .arg(exportButton ? exportButton->property("enabled").toBool() : false)
                  .arg(editButton ? editButton->property("enabled").toBool() : false)
                  .arg(editButton ? editButton->property("checked").toBool() : false)
                  .arg(ocrActionEnabled).arg(ocrExpected).arg(ocrStatus));
        {
            struct MenuBinding {
                const char *button;
                const char *menu;
            };
            const MenuBinding bindings[] = {
                {"exportMenuButton", "ExportMenu"},
                {"screenshotModeMenuButton", "ScreenshotModeMenu"},
                {"recordingModeMenuButton", "RecordingModeMenu"},
                {"optionsMenuButton", "OptionsMenu"},
            };
            bool rolesOk = true;
            bool downOk = true;
            QStringList roleDetails;
            for (const MenuBinding &binding : bindings) {
                QObject *button = findByName(viewerRoot, QString::fromLatin1(binding.button));
                QObject *menu = engine->singletonInstance<QObject *>(
                    QStringLiteral("org.kde.spectacle.private"), QString::fromLatin1(binding.menu));
                const int role = attachedProperty(button, QStringLiteral("Accessible"), "role").toInt();
                roleDetails.append(QStringLiteral("%1=%2").arg(QString::fromLatin1(binding.button)).arg(role));
                if (!button || role != 0x39) { // QAccessible::ButtonMenu
                    rolesOk = false;
                }
                if (!button || !menu) {
                    downOk = false;
                    continue;
                }
                menu->setProperty("visible", true);
                pump(3);
                const bool downOn = button->property("down").toBool();
                menu->setProperty("visible", false);
                pump(3);
                const bool downOff = !button->property("down").toBool();
                if (!downOn || !downOff) {
                    downOk = false;
                    roleDetails.append(QStringLiteral("%1:down=%2/%3")
                                           .arg(QString::fromLatin1(binding.button))
                                           .arg(downOn).arg(downOff));
                }
            }
            check("viewer_menu_buttons_accessible_role_down",
                  rolesOk && downOk,
                  roleDetails.join(QStringLiteral("|")));
        }
        const QString recordingTip = attachedProperty(newRecordingButton,
            QStringLiteral("ToolTip"), "text").toString();
        check("viewer_recording_menu_tooltip",
              newRecordingButton
                  && recordingTip == QStringLiteral("This feature is not supported on the current platform"),
              recordingTip);
        bool recordingDisabledWithoutSupport = false;
        if (vVideoPlatform && newRecordingButton) {
            QMetaObject::invokeMethod(vVideoPlatform, "setFakeModes",
                                      Q_ARG(int, 0), Q_ARG(int, 15));
            pump(4);
            recordingDisabledWithoutSupport = !newRecordingButton->property("enabled").toBool();
            QMetaObject::invokeMethod(vVideoPlatform, "setFakeModes",
                                      Q_ARG(int, 7), Q_ARG(int, 15));
            pump(4);
        }
        check("viewer_recording_menu_disabled_without_support",
              recordingDisabledWithoutSupport && newRecordingButton
                  && newRecordingButton->property("enabled").toBool(),
              QStringLiteral("disabled=%1 enabledAfter=%2")
                  .arg(recordingDisabledWithoutSupport)
                  .arg(newRecordingButton ? newRecordingButton->property("enabled").toString() : QStringLiteral("?")));
        const qreal separatorX = headerSeparator ? headerSeparator->property("x").toDouble() : -1.0;
        const qreal editX = editButton ? editButton->property("x").toDouble() : -1.0;
        const qreal newScreenshotX = newScreenshotButton
            ? newScreenshotButton->property("x").toDouble() : -1.0;
        check("viewer_header_separator_between_actions",
              headerSeparator && editButton && newScreenshotButton
                  && separatorX > editX && separatorX < newScreenshotX,
              QStringLiteral("sep=%1 edit=%2 newShot=%3")
                  .arg(separatorX).arg(editX).arg(newScreenshotX));
        if (editButton) {
            clickObject(&viewer, editButton);
            pump(6);
            const bool toggledOn = viewer.isAnnotating()
                && viewerRoot->property("state").toString() == QStringLiteral("annotating")
                && editButton->property("checked").toBool();
            clickObject(&viewer, editButton);
            pump(6);
            const bool toggledOff = !viewer.isAnnotating()
                && viewerRoot->property("state").toString() == QStringLiteral("normal")
                && !editButton->property("checked").toBool();
            check("viewer_edit_button_toggles_annotating", toggledOn && toggledOff,
                  QStringLiteral("on=%1 off=%2 state=%3")
                      .arg(toggledOn).arg(toggledOff)
                      .arg(viewerRoot->property("state").toString()));
        } else {
            check("viewer_edit_button_toggles_annotating", false, QStringLiteral("missing edit button"));
        }
    }

    viewer.setAnnotating(true);
    pump(6);
    check("viewer_annotating_state",
          viewerRoot->property("state").toString() == QStringLiteral("annotating"),
          viewerRoot->property("state").toString());
    check("viewer_annotations_toolbar_present",
          countClass(viewerRoot, QStringLiteral("AnnotationsToolBarContents")) >= 1,
          QString::number(countClass(viewerRoot, QStringLiteral("AnnotationsToolBarContents"))));
    {
        QObject *annotationsBar = findByName(viewerRoot, QStringLiteral("viewerAnnotationsToolBar"));
        QObject *separator = findByName(viewerRoot, QStringLiteral("viewerSeparator"));
        QObject *footer = findByName(viewerRoot, QStringLiteral("viewerFooterLoader"));
        QObject *contents = findFirstClass(viewerRoot, QStringLiteral("AnnotationsToolBarContents"));
        QObject *zoomLabel = findByName(viewerRoot, QStringLiteral("viewerZoomLabel"));
        QObject *zoomEditor = findByName(viewerRoot, QStringLiteral("viewerZoomEditor"));
        QObject *optionsLoader = findByName(viewerRoot, QStringLiteral("viewerOptionsLoader"));
        const bool barsVisible = waitUntil([&]() {
            return annotationsBar && annotationsBar->property("visible").toBool()
                && separator && separator->property("visible").toBool()
                && footer && footer->property("visible").toBool();
        }, 120);
        bool flowEvalOk = false;
        const bool flowTopOk = evaluateOn(contents,
            QStringLiteral("flow === Grid.TopToBottom"), &flowEvalOk).toBool();
        const bool layoutOk = flowTopOk
            && contents && contents->property("displayMode").toInt() == 0
            && contents->property("showNoneButton").toBool();
        const bool noneButton = findButtonByText(contents, QStringLiteral("None")) != nullptr;
        bool percentOk = false;
        const QString percentText = evaluateOn(zoomEditor,
            QStringLiteral("textFromValue(100, Qt.locale('en_US'))"), &percentOk).toString();
        QObject *undoButton = findButtonByText(viewerRoot, QStringLiteral("Undo"));
        QObject *redoButton = findButtonByText(viewerRoot, QStringLiteral("Redo"));
        const bool undoRedoOk = undoButton && redoButton
            && undoButton->property("autoRepeat").toBool()
            && redoButton->property("autoRepeat").toBool()
            && !undoButton->property("enabled").toBool()
            && !redoButton->property("enabled").toBool();
        const int textMenus = countClass(viewerRoot, QStringLiteral("TextContextMenuConnection"));
        check("viewer_annotating_layout_and_footer",
              barsVisible && annotationsBar && annotationsBar->property("width").toDouble() > 0
                  && footer && footer->property("height").toDouble() > 0
                  && flowEvalOk && layoutOk && noneButton
                  && zoomLabel && zoomLabel->property("text").toString() == QStringLiteral("Zoom:")
                  && zoomEditor
                  && zoomEditor->property("from").toDouble()
                      >= minZoom * 100.0 - 2.0
                  && zoomEditor->property("to").toDouble()
                      <= maxZoom * 100.0 + 2.0
                  && zoomEditor->property("stepSize").toDouble() == 25.0
                  && percentOk && percentText.contains(QStringLiteral("%"))
                  && optionsLoader,
              QStringLiteral("bars=%1 ab=%2 footer=%3 layoutOk=%4 evalOk=%5 none=%6 zoomEditor=%7 from=%8 to=%9 percent=[%10] options=%11")
                  .arg(barsVisible)
                  .arg(annotationsBar ? annotationsBar->property("width").toDouble() : -1.0)
                  .arg(footer ? footer->property("height").toDouble() : -1.0)
                  .arg(layoutOk).arg(flowEvalOk).arg(noneButton)
                  .arg(zoomEditor != nullptr)
                  .arg(zoomEditor ? zoomEditor->property("from").toDouble() : -1.0)
                  .arg(zoomEditor ? zoomEditor->property("to").toDouble() : -1.0)
                  .arg(percentText).arg(optionsLoader != nullptr));
        const QString zoomTip = attachedProperty(zoomEditor, QStringLiteral("ToolTip"), "text").toString();
        bool alignEvalOk = false;
        const bool zoomAlignRight = evaluateOn(zoomEditor,
            QStringLiteral("contentItem.horizontalAlignment === Text.AlignRight"), &alignEvalOk).toBool();
        bool fromTextEvalOk = false;
        const double zoomFromText = evaluateOn(zoomEditor,
            QStringLiteral("valueFromText('250%', Qt.locale('en_US'))"), &fromTextEvalOk).toDouble();
        check("viewer_zoom_tooltip_alignment_parser",
              zoomTip == QStringLiteral("Image Zoom") && zoomAlignRight && alignEvalOk
                  && fromTextEvalOk && std::abs(zoomFromText - 250.0) < 0.01,
              QStringLiteral("tip=[%1] align=%2/%3 fromText=%4/%5")
                  .arg(zoomTip).arg(zoomAlignRight).arg(alignEvalOk)
                  .arg(zoomFromText).arg(fromTextEvalOk));
        {
            QObject *inlineList = findByName(viewerRoot, QStringLiteral("viewerInlineMessageList"));
            const qreal barRight = annotationsBar
                ? annotationsBar->property("x").toDouble() + annotationsBar->property("width").toDouble()
                : -1.0;
            const qreal inlineX = inlineList ? inlineList->property("x").toDouble() : -1.0;
            const qreal inlineWidth = inlineList ? inlineList->property("width").toDouble() : -1.0;
            const bool anchored = inlineList && annotationsBar
                && std::abs(inlineX - barRight) < 2.0 && inlineWidth > 0
                && std::abs((inlineX + inlineWidth) - viewerRoot->width()) < 2.5;
            check("viewer_annotating_inline_geometry", anchored,
                  QStringLiteral("x=%1 barRight=%2 width=%3 rootW=%4")
                      .arg(inlineX).arg(barRight).arg(inlineWidth).arg(viewerRoot->width()));
        }
        {
            QObject *wheelHandler = findByName(viewerRoot, QStringLiteral("viewerScreenshotWheelHandler"));
            QObject *pinchHandler = findByName(viewerRoot, QStringLiteral("viewerScreenshotPinchHandler"));
            QObject *zoomInShortcut = findByName(viewerRoot, QStringLiteral("viewerZoomInShortcut"));
            QObject *zoomOutShortcut = findByName(viewerRoot, QStringLiteral("viewerZoomOutShortcut"));
            pump(20);
            const double zoomStart = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            clickKeyOnWindow(&viewer, Qt::Key_Plus, Qt::ControlModifier);
            pump(4);
            const double zoomAfterIn = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            clickKeyOnWindow(&viewer, Qt::Key_Minus, Qt::ControlModifier);
            pump(4);
            const double zoomAfterOut = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            const bool zoomInInvoked = zoomInShortcut && zoomInShortcut->property("enabled").toBool();
            const bool zoomOutInvoked = zoomOutShortcut && zoomOutShortcut->property("enabled").toBool();
            bool seqEvalOk = false;
            const bool seqInMatches = evaluateOn(zoomInShortcut,
                QStringLiteral("sequences.length > 0 && sequences[0] == StandardKey.ZoomIn"),
                &seqEvalOk).toBool();
            bool seqOutEvalOk = false;
            const bool seqOutMatches = evaluateOn(zoomOutShortcut,
                QStringLiteral("sequences.length > 0 && sequences[0] == StandardKey.ZoomOut"),
                &seqOutEvalOk).toBool();
            const bool wheelOk = wheelHandler
                && evaluateOn(wheelHandler, QStringLiteral("scrollFlickableTarget")).toBool();
            const bool pinchOk = pinchHandler
                && pinchHandler->property("acceptedButtons").toInt() == int(Qt::LeftButton);
            check("viewer_zoom_handlers_and_shortcuts",
                  wheelHandler && pinchHandler && zoomInShortcut && zoomOutShortcut
                      && wheelOk && pinchOk
                      && zoomInInvoked && zoomOutInvoked
                      && zoomAfterIn > zoomStart + 0.01
                      && zoomAfterOut < zoomAfterIn - 0.01
                      && seqEvalOk && seqInMatches
                      && seqOutEvalOk && seqOutMatches,
                  QStringLiteral("wheel=%1/%2 pinch=%3 in=%4 out=%5 zoom=%6->%7->%8 seqIn=%9/%10 seqOut=%11/%12")
                      .arg(wheelHandler != nullptr).arg(wheelOk)
                      .arg(pinchOk).arg(zoomInInvoked).arg(zoomOutInvoked)
                      .arg(zoomStart).arg(zoomAfterIn).arg(zoomAfterOut)
                      .arg(seqInMatches).arg(seqEvalOk)
                      .arg(seqOutMatches).arg(seqOutEvalOk));

            const double zoomBeforeWheel = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            if (screenshotView && viewer.isVisible()) {
                const QPointF local(viewer.width() / 2.0, viewer.height() / 2.0);
                const QPointF global(viewer.position().x() + local.x(),
                                     viewer.position().y() + local.y());
                QWheelEvent wheel(local, global, QPoint(), QPoint(0, 120),
                                  Qt::NoButton, Qt::ControlModifier,
                                  Qt::NoScrollPhase, false);
                QCoreApplication::sendEvent(&viewer, &wheel);
                pump(5);
            }
            const double zoomAfterWheel = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            check("viewer_zoom_ctrl_wheel_120",
                  std::abs(zoomAfterWheel - zoomBeforeWheel) > 0.01,
                  QStringLiteral("before=%1 after=%2").arg(zoomBeforeWheel).arg(zoomAfterWheel));

            evaluateOn(screenshotView, QStringLiteral("zoomToPercent(maxZoom)"));
            pump(3);
            const double clampedMax = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            evaluateOn(screenshotView, QStringLiteral("zoomToPercent(minZoom)"));
            pump(3);
            const double clampedMin = screenshotView
                ? screenshotView->property("currentZoom").toDouble() : 0.0;
            check("viewer_zoom_clamps_min_max",
                  std::abs(clampedMax - maxZoom) < 0.01
                      && std::abs(clampedMin - minZoom) < 0.01,
                  QStringLiteral("max=%1/%2 min=%3/%4")
                      .arg(clampedMax).arg(maxZoom).arg(clampedMin).arg(minZoom));

            // Pan em modo anotação: cursor mão aberta/fechada quando há conteúdo maior que viewport.
            QObject *tool = document ? document->property("tool").value<QObject *>() : nullptr;
            const QVariant originalToolType = tool ? tool->property("type") : QVariant();
            if (tool) {
                tool->setProperty("type", 0); // AnnotationTool.NoTool
            }
            evaluateOn(screenshotView, QStringLiteral("zoomToPercent(maxZoom)"));
            pump(5);
            auto *annotMouse = qobject_cast<QQuickItem *>(
                findByName(viewerRoot, QStringLiteral("viewerScreenshotMouseArea")));
            const bool panEnabled = annotMouse && annotMouse->isEnabled();
            const int panOpen = annotMouse ? int(annotMouse->cursor().shape()) : -1;
            const QPoint panCenter(viewer.width() / 2, viewer.height() / 2);
            if (panEnabled) {
                QTest::mousePress(&viewer, Qt::LeftButton, Qt::NoModifier, panCenter, 5);
                pump(3);
            }
            const int panPressed = annotMouse ? int(annotMouse->cursor().shape()) : -1;
            if (panEnabled) {
                QTest::mouseRelease(&viewer, Qt::LeftButton, Qt::NoModifier, panCenter, 5);
                pump(3);
            }
            if (tool && originalToolType.isValid()) {
                tool->setProperty("type", originalToolType);
            }
            evaluateOn(screenshotView, QStringLiteral("zoomToPercent(fitZoom)"));
            pump(4);
            check("viewer_pan_cursor_when_content_overflow",
                  panEnabled && panOpen == int(Qt::OpenHandCursor)
                      && panPressed == int(Qt::ClosedHandCursor),
                  QStringLiteral("enabled=%1 open=%2 pressed=%3")
                      .arg(panEnabled).arg(panOpen).arg(panPressed));
        }
        check("viewer_undo_redo_annotating", undoRedoOk,
              QStringLiteral("undo=%1 redo=%2 enabled=%3/%4 autoRepeat=%5/%6")
                  .arg(undoButton != nullptr).arg(redoButton != nullptr)
                  .arg(undoButton ? undoButton->property("enabled").toString() : QStringLiteral("?"))
                  .arg(redoButton ? redoButton->property("enabled").toString() : QStringLiteral("?"))
                  .arg(undoButton ? undoButton->property("autoRepeat").toString() : QStringLiteral("?"))
                  .arg(redoButton ? redoButton->property("autoRepeat").toString() : QStringLiteral("?")));
        check("viewer_text_context_menu_fields", textMenus >= 1,
              QStringLiteral("connections=%1").arg(textMenus));
        check("viewer_annotating_inline_messages_anchored",
              findByName(viewerRoot, QStringLiteral("viewerInlineMessageList")) != nullptr
                  && annotationsBar && footer,
              QStringLiteral("inline=%1 bar=%2 footer=%3")
                  .arg(findByName(viewerRoot, QStringLiteral("viewerInlineMessageList")) != nullptr)
                  .arg(annotationsBar != nullptr).arg(footer != nullptr));
    }
    viewer.setAnnotating(false);
    pump(6);
    const QString normalState = viewerRoot->property("state").toString();
    check("viewer_normal_state_restored",
          normalState == QStringLiteral("normal"),
          normalState);
    {
        QObject *annotationsBar = findByName(viewerRoot, QStringLiteral("viewerAnnotationsToolBar"));
        QObject *footer = findByName(viewerRoot, QStringLiteral("viewerFooterLoader"));
        const bool hidden = waitUntil([&]() {
            return (!annotationsBar || !annotationsBar->property("visible").toBool())
                && (!footer || !footer->property("visible").toBool());
        }, 80);
        check("viewer_normal_hides_annotating_bars", hidden,
              QStringLiteral("barVisible=%1 footerVisible=%2")
                  .arg(annotationsBar ? annotationsBar->property("visible").toBool() : false)
                  .arg(footer ? footer->property("visible").toBool() : false));
    }
    {
        // UIV-29: presets de título do CaptureWindow (Timer/Unsaved/Saved/Modified/default).
        bool timerOk = false;
        const int savedRemaining = vCore ? vCore->property("captureTimeRemaining").toInt() : 0;
        if (vCore) {
            vCore->setProperty("captureTimeRemaining", 2500);
        }
        viewer.applyTitlePreset(CaptureWindow::Timer);
        const QString timerTitle = viewer.title();
        timerOk = timerTitle == QStringLiteral("3 seconds");
        if (vCore) {
            vCore->setProperty("captureTimeRemaining", savedRemaining);
        }
        viewer.applyTitlePreset(CaptureWindow::Unsaved);
        const QString unsavedTitle = viewer.title();
        viewer.applyTitlePreset(CaptureWindow::Saved, QStringLiteral("foto.png"));
        const QString savedTitle = viewer.title();
        viewer.applyTitlePreset(CaptureWindow::Modified, QStringLiteral("foto.png"));
        const QString modifiedTitle = viewer.title();
        viewer.applyTitlePreset(CaptureWindow::Default);
        const QString defaultTitle = viewer.title();
        const QString expectedDefault = QGuiApplication::applicationDisplayName().isEmpty()
            ? QCoreApplication::applicationName()
            : QGuiApplication::applicationDisplayName();
        viewer.setTitle(QStringLiteral("Previous Title"));
        const int savedRemaining2 = vCore ? vCore->property("captureTimeRemaining").toInt() : 0;
        if (vCore) {
            vCore->setProperty("captureTimeRemaining", 3000);
        }
        CaptureWindow::setTitleForAll(CaptureWindow::Timer);
        const QString timerAllTitle = viewer.title();
        CaptureWindow::setTitleForAll(CaptureWindow::Previous);
        const QString previousTitle = viewer.title();
        CaptureWindow::setTitleForAll(CaptureWindow::Default);
        if (vCore) {
            vCore->setProperty("captureTimeRemaining", savedRemaining2);
        }
        viewer.setTitle(defaultTitle);
        check("viewer_title_presets",
              timerOk && unsavedTitle == QStringLiteral("Unsaved*")
                  && savedTitle == QStringLiteral("foto.png")
                  && modifiedTitle == QStringLiteral("foto.png*")
                  && defaultTitle == expectedDefault
                  && timerAllTitle == QStringLiteral("3 seconds")
                  && previousTitle == QStringLiteral("Previous Title"),
              QStringLiteral("timer=[%1] unsaved=[%2] saved=[%3] modified=[%4] default=[%5] timerAll=[%6] previous=[%7]")
                  .arg(timerTitle, unsavedTitle, savedTitle, modifiedTitle, defaultTitle,
                       timerAllTitle, previousTitle));
    }
    {
        QStringList shortcutKeys;
        for (QShortcut *shortcut : viewer.findChildren<QShortcut *>()) {
            shortcutKeys.append(shortcut->key().toString());
        }
        check("viewer_window_shortcuts_registered",
              shortcutKeys.contains(QKeySequence(QKeySequence::Save).toString())
                  && shortcutKeys.contains(QKeySequence(QKeySequence::SaveAs).toString())
                  && shortcutKeys.contains(QKeySequence(QKeySequence::Copy).toString())
                  && shortcutKeys.contains(QKeySequence(QKeySequence::Print).toString()),
              shortcutKeys.join(QStringLiteral(",")));
        QObject *zoomInShortcut = findByName(viewerRoot, QStringLiteral("viewerZoomInShortcut"));
        QObject *zoomOutShortcut = findByName(viewerRoot, QStringLiteral("viewerZoomOutShortcut"));
        check("viewer_zoom_shortcuts_disabled_normal",
              zoomInShortcut && zoomOutShortcut
                  && !zoomInShortcut->property("enabled").toBool()
                  && !zoomOutShortcut->property("enabled").toBool(),
              QStringLiteral("in=%1 out=%2")
                  .arg(zoomInShortcut ? zoomInShortcut->property("enabled").toString() : QStringLiteral("?"))
                  .arg(zoomOutShortcut ? zoomOutShortcut->property("enabled").toString() : QStringLiteral("?")));
    }
    {
        clickKeyOnWindow(&viewer, Qt::Key_N, Qt::ControlModifier);
        pump(4);
        clickKeyOnWindow(&viewer, Qt::Key_F1);
        pump(4);
        clickKeyOnWindow(&viewer, Qt::Key_Comma,
                         Qt::ControlModifier | Qt::ShiftModifier);
        pump(8);
        QWindow *prefsWindow = nullptr;
        for (QWindow *top : QGuiApplication::topLevelWindows()) {
            if (top != &viewer && top->isVisible()
                && top->title().contains(QStringLiteral("Configure Spectacle"))) {
                prefsWindow = top;
            }
        }
        check("viewer_global_shortcuts_and_preferences",
              prefsWindow != nullptr,
              prefsWindow ? prefsWindow->title() : QStringLiteral("missing"));
        if (prefsWindow) {
            prefsWindow->close();
            pump(3);
        }
    }
    {
        bool rtlEvalOk = false;
        const bool mirrorLtr = evaluateOn(viewerRoot, QStringLiteral("LayoutMirroring.enabled")).toBool();
        QObject *annotationsBar = findByName(viewerRoot, QStringLiteral("viewerAnnotationsToolBar"));
        QObject *headerButtons = findByName(viewerRoot, QStringLiteral("viewerHeaderButtons"));
        const bool barMirrorLtr = annotationsBar && annotationsBar->property("mirrored").toBool();
        const bool gridMirrorLtr = headerButtons && headerButtons->property("mirrored").toBool();
        QGuiApplication::setLayoutDirection(Qt::RightToLeft);
        pump(5);
        const bool mirrorRtl = evaluateOn(viewerRoot, QStringLiteral("LayoutMirroring.enabled"), &rtlEvalOk).toBool();
        const bool childrenInherit = evaluateOn(viewerRoot,
            QStringLiteral("LayoutMirroring.childrenInherit")).toBool();
        const bool barMirrorRtl = annotationsBar && annotationsBar->property("mirrored").toBool();
        const bool gridMirrorRtl = headerButtons && headerButtons->property("mirrored").toBool();
        QGuiApplication::setLayoutDirection(Qt::LeftToRight);
        pump(4);
        check("viewer_rtl_mirroring",
              !mirrorLtr && mirrorRtl && rtlEvalOk && childrenInherit
                  && annotationsBar && !barMirrorLtr && barMirrorRtl
                  && headerButtons && !gridMirrorLtr && gridMirrorRtl,
              QStringLiteral("ltr=%1 rtl=%2 ok=%3 inherit=%4 bar=%5/%6/%7 grid=%8/%9")
                  .arg(mirrorLtr).arg(mirrorRtl).arg(rtlEvalOk).arg(childrenInherit)
                  .arg(annotationsBar != nullptr).arg(barMirrorLtr).arg(barMirrorRtl)
                  .arg(gridMirrorLtr).arg(gridMirrorRtl));
    }

    // [ViewerWindow]: salva o tamanho ao fechar e restaura no próximo viewer.
    viewer.resize(704, 560);
    pump(4);
    const QSize savedViewerSize = viewer.size();
    check("viewer_resize_updates_root",
          viewerRoot && std::abs(viewerRoot->width() - viewer.width()) < 1.5
              && std::abs(viewerRoot->height() - viewer.height()) < 1.5,
          QStringLiteral("root=%1x%2 window=%3x%4")
              .arg(viewerRoot ? viewerRoot->width() : 0)
              .arg(viewerRoot ? viewerRoot->height() : 0)
              .arg(viewer.width()).arg(viewer.height()));
    viewer.close();
    pump(4);
    bool configHasViewerWindow = false;
    const QString configPath = QString::fromLocal8Bit(qgetenv("SPECTACLE_CONFIG"));
    if (!configPath.isEmpty()) {
        QFile configFile(configPath);
        if (configFile.open(QIODevice::ReadOnly)) {
            const QString content = QString::fromUtf8(configFile.readAll());
            configHasViewerWindow = content.contains(QStringLiteral("[ViewerWindow]"))
                && content.contains(QStringLiteral("screen: Width="))
                && content.contains(QStringLiteral("screen: Height="));
        }
    }
    check("viewer_window_size_saved",
          savedViewerSize == QSize(704, 560) && (configPath.isEmpty() || configHasViewerWindow),
          QStringLiteral("size=%1x%2 config=%3 hasGroup=%4")
              .arg(savedViewerSize.width()).arg(savedViewerSize.height())
              .arg(configPath).arg(configHasViewerWindow));
    {
        CaptureWindow restoredViewer;
        const bool restoredLoaded = restoredViewer.loadViewer();
        restoredViewer.show();
        pump(4);
        check("viewer_window_size_restored",
              restoredLoaded && restoredViewer.size() == savedViewerSize,
              QStringLiteral("loaded=%1 size=%2x%3 expected=%4x%5")
                  .arg(restoredLoaded)
                  .arg(restoredViewer.width()).arg(restoredViewer.height())
                  .arg(savedViewerSize.width()).arg(savedViewerSize.height()));
        restoredViewer.close();
        pump(2);
    }

    // ---------------- ViewerPage.qml em modo vídeo + RecordingView/player ----------------
    {
        QTemporaryDir mediaDir;
        const QString mediaRoot = mediaDir.path();
        auto generateMedia = [&](const QString &name, const QStringList &args) {
            QStringList fullArgs{QStringLiteral("-y"), QStringLiteral("-loglevel"),
                                  QStringLiteral("error")};
            fullArgs.append(args);
            fullArgs.append(mediaRoot + QStringLiteral("/") + name);
            return QProcess::execute(QStringLiteral("ffmpeg"), fullArgs) == 0;
        };
        const bool mediaGenerated =
            generateMedia(QStringLiteral("anim.gif"),
                          {QStringLiteral("-f"), QStringLiteral("lavfi"), QStringLiteral("-i"),
                           QStringLiteral("testsrc=size=64x64:rate=5:duration=0.6")})
            && generateMedia(QStringLiteral("anim.webp"),
                             {QStringLiteral("-f"), QStringLiteral("lavfi"), QStringLiteral("-i"),
                              QStringLiteral("testsrc=size=64x64:rate=5:duration=0.6"),
                              QStringLiteral("-c:v"), QStringLiteral("libwebp_anim")})
            && generateMedia(QStringLiteral("clip.webm"),
                             {QStringLiteral("-f"), QStringLiteral("lavfi"), QStringLiteral("-i"),
                              QStringLiteral("testsrc=size=64x64:rate=10:duration=1"),
                              QStringLiteral("-c:v"), QStringLiteral("libvpx-vp9"),
                              QStringLiteral("-b:v"), QStringLiteral("80k")})
            && generateMedia(QStringLiteral("clip.mp4"),
                             {QStringLiteral("-f"), QStringLiteral("lavfi"), QStringLiteral("-i"),
                              QStringLiteral("testsrc=size=64x64:rate=10:duration=1"),
                              QStringLiteral("-c:v"), QStringLiteral("libx264"),
                              QStringLiteral("-pix_fmt"), QStringLiteral("yuv420p")});
        check("viewer_video_media_fixtures_generated", mediaGenerated,
              QStringLiteral("dir=%1").arg(mediaRoot));
        CaptureWindow videoViewer;
        videoViewer.resize(820, 620);
        const bool videoViewerLoaded = videoViewer.loadViewer();
        videoViewer.show();
        pump(8);
        QQuickItem *videoRoot = videoViewer.overlayRoot();
        QQmlEngine *videoEngine = videoViewer.engine();
        QObject *videoCore = videoEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
        check("viewer_video_load",
              videoViewerLoaded && videoRoot != nullptr && videoCore != nullptr);
        if (videoViewerLoaded && videoRoot && videoCore) {
            videoCore->setProperty("videoMode", true);
            videoCore->setProperty("currentVideo",
                                   QUrl::fromLocalFile(mediaRoot + QStringLiteral("/clip.webm")));
            pump(6);
            check("viewer_video_mode_uses_recording_view",
                  countClass(videoRoot, QStringLiteral("RecordingView")) >= 1
                      && countClass(videoRoot, QStringLiteral("ScreenshotView")) == 0,
                  QStringLiteral("RecordingView=%1 ScreenshotView=%2")
                      .arg(countClass(videoRoot, QStringLiteral("RecordingView")))
                      .arg(countClass(videoRoot, QStringLiteral("ScreenshotView"))));

            auto findActionWithText = [&](const QString &text) -> QObject * {
                for (QObject *object : allObjects(videoRoot)) {
                    const QMetaObject *mo = object->metaObject();
                    if (mo->indexOfProperty("enabled") >= 0
                        && mo->indexOfProperty("text") >= 0
                        && object->property("text").toString() == text) {
                        return object;
                    }
                }
                return nullptr;
            };
            QObject *saveAction = findActionWithText(QStringLiteral("Save"));
            QObject *saveAsAction = findActionWithText(QStringLiteral("Save As…"));
            QObject *copyAction = findActionWithText(QStringLiteral("Copy"));
            QObject *copyLocationAction = findActionWithText(QStringLiteral("Copy Location"));
            QObject *editAction = findActionWithText(QStringLiteral("Edit…"));
            QObject *exportButton = findByText(videoRoot, QStringLiteral("Export"));
            check("viewer_video_actions_state",
                  saveAction && !saveAction->property("enabled").toBool()
                      && saveAsAction && saveAsAction->property("enabled").toBool()
                      && copyAction && !copyAction->property("enabled").toBool()
                      && copyLocationAction && copyLocationAction->property("enabled").toBool()
                      && editAction && !editAction->property("enabled").toBool()
                      && exportButton && !exportButton->property("visible").toBool(),
                  QStringLiteral("save=%1 saveAs=%2 copy=%3 copyLoc=%4 edit=%5 exportVis=%6")
                      .arg(saveAction ? saveAction->property("enabled").toString() : QStringLiteral("?"))
                      .arg(saveAsAction ? saveAsAction->property("enabled").toString() : QStringLiteral("?"))
                      .arg(copyAction ? copyAction->property("enabled").toString() : QStringLiteral("?"))
                      .arg(copyLocationAction ? copyLocationAction->property("enabled").toString() : QStringLiteral("?"))
                      .arg(editAction ? editAction->property("enabled").toString() : QStringLiteral("?"))
                      .arg(exportButton ? exportButton->property("visible").toString() : QStringLiteral("?")));
            QObject *saveButton = findButtonByText(videoRoot, QStringLiteral("Save"));
            QObject *saveAsButton = findButtonByText(videoRoot, QStringLiteral("Save As…"));
            QObject *copyButton = findButtonByText(videoRoot, QStringLiteral("Copy"));
            QObject *ocrButton = findButtonByText(videoRoot, QStringLiteral("Extract Text"));
            QObject *copyLocationButton = findButtonByText(videoRoot, QStringLiteral("Copy Location"));
            QObject *editButton = findButtonByText(videoRoot, QStringLiteral("Edit…"));
            QObject *annotationsBar = findByName(videoRoot, QStringLiteral("viewerAnnotationsToolBar"));
            QObject *footer = findByName(videoRoot, QStringLiteral("viewerFooterLoader"));
            QObject *undoLoader = findByName(videoRoot, QStringLiteral("viewerHeaderUndoRedoLoader"));
            const int undoRedoCount = countClass(videoRoot, QStringLiteral("UndoRedoGroup"));
            check("viewer_video_action_buttons_and_bars",
                  saveButton && !saveButton->property("visible").toBool()
                      && saveAsButton && saveAsButton->property("visible").toBool()
                      && saveAsButton->property("display").toInt() == 2 // TextBesideIcon
                      && copyButton && !copyButton->property("visible").toBool()
                      && ocrButton && !ocrButton->property("visible").toBool()
                      && copyLocationButton && copyLocationButton->property("visible").toBool()
                      && editButton && !editButton->property("visible").toBool()
                      && (!annotationsBar || !annotationsBar->property("visible").toBool())
                      && (!footer || !footer->property("visible").toBool())
                      && undoRedoCount == 0
                      && (!undoLoader || undoLoader->property("state").toString() == QStringLiteral("inactive")),
                  QStringLiteral("save=%1 saveAs=%2/%3 copy=%4 ocr=%5 copyLoc=%6 edit=%7 barVis=%8 footerVis=%9 undo=%10 loader=%11")
                      .arg(saveButton ? saveButton->property("visible").toString() : QStringLiteral("?"))
                      .arg(saveAsButton ? saveAsButton->property("visible").toString() : QStringLiteral("?"))
                      .arg(saveAsButton ? saveAsButton->property("display").toInt() : -1)
                      .arg(copyButton ? copyButton->property("visible").toString() : QStringLiteral("?"))
                      .arg(ocrButton ? ocrButton->property("visible").toString() : QStringLiteral("?"))
                      .arg(copyLocationButton ? copyLocationButton->property("visible").toString() : QStringLiteral("?"))
                      .arg(editButton ? editButton->property("visible").toString() : QStringLiteral("?"))
                      .arg(annotationsBar ? annotationsBar->property("visible").toString() : QStringLiteral("?"))
                      .arg(footer ? footer->property("visible").toString() : QStringLiteral("?"))
                      .arg(undoRedoCount)
                      .arg(undoLoader ? undoLoader->property("state").toString() : QStringLiteral("?")));

            QObject *recordingView = nullptr;
            QObject *mediaPlayer = nullptr;
            QObject *seekSlider = nullptr;
            QObject *floatingToolBar = nullptr;
            for (QObject *object : allObjects(videoRoot)) {
                const QMetaObject *mo = object->metaObject();
                const QString className = QString::fromLatin1(mo->className());
                if (!recordingView && mo->indexOfProperty("hasAnimatedImage") >= 0
                    && mo->indexOfProperty("hasContent") >= 0) {
                    recordingView = object;
                }
                if (!mediaPlayer && mo->indexOfProperty("playbackState") >= 0
                    && mo->indexOfProperty("duration") >= 0
                    && mo->indexOfProperty("hasVideo") >= 0
                    && mo->indexOfProperty("position") >= 0) {
                    mediaPlayer = object;
                }
                if (!seekSlider && className.contains(QStringLiteral("Slider"))
                    && mo->indexOfProperty("from") >= 0 && mo->indexOfProperty("to") >= 0
                    && mo->indexOfProperty("value") >= 0) {
                    seekSlider = object;
                }
                if (!floatingToolBar && className.contains(QStringLiteral("FloatingToolBar"))) {
                    floatingToolBar = object;
                }
            }
            auto waitFor = [&](const std::function<bool()> &predicate, int iterations = 200) {
                for (int i = 0; i < iterations; ++i) {
                    if (predicate()) {
                        return true;
                    }
                    pump(1);
                }
                return predicate();
            };
            check("recording_view_player_objects_found",
                  recordingView && mediaPlayer && seekSlider && floatingToolBar,
                  QStringLiteral("view=%1 player=%2 slider=%3 toolbar=%4")
                      .arg(recordingView != nullptr).arg(mediaPlayer != nullptr)
                      .arg(seekSlider != nullptr).arg(floatingToolBar != nullptr));
            if (recordingView && mediaPlayer && seekSlider) {
                // A FloatingToolBar só aparece no hover; força sua exibição para
                // inspecionar a barra de seek/label em offscreen.
                if (floatingToolBar) {
                    floatingToolBar->setProperty("visible", true);
                    floatingToolBar->setProperty("opacity", 1.0);
                    pump(2);
                }
                const bool webmLoaded = waitFor([&] {
                    return !recordingView->property("hasAnimatedImage").toBool()
                        && recordingView->property("hasContent").toBool()
                        && mediaPlayer->property("hasVideo").toBool()
                        && mediaPlayer->property("duration").toLongLong() > 0;
                });
                const qint64 webmDuration = mediaPlayer->property("duration").toLongLong();
                check("recording_view_webm_loads_media_player",
                      webmLoaded && webmDuration >= 900
                          && seekSlider->property("visible").toBool(),
                      QStringLiteral("loaded=%1 duration=%2 visible=%3")
                          .arg(webmLoaded).arg(webmDuration)
                          .arg(seekSlider->property("visible").toBool()));
                bool hasTimeLabel = false;
                for (QObject *object : allObjects(videoRoot)) {
                    if (object->metaObject()->indexOfProperty("text") >= 0
                        && object->property("text").toString().contains(QStringLiteral(" / "))) {
                        hasTimeLabel = true;
                        break;
                    }
                }
                check("recording_view_webm_time_label", hasTimeLabel,
                      collectTexts(videoRoot).join(QStringLiteral("|")));
                check("recording_view_webm_paused_after_load",
                      !recordingView->property("playing").toBool(),
                      recordingView->property("playing").toString());

                QMetaObject::invokeMethod(mediaPlayer, "setPosition", Qt::DirectConnection,
                                          Q_ARG(qint64, 500));
                const bool seekOk = waitFor([&] {
                    const qint64 position = mediaPlayer->property("position").toLongLong();
                    return position >= 350 && position <= 850;
                }, 60);
                check("recording_view_webm_seek_updates_position",
                      seekOk && std::abs(seekSlider->property("value").toDouble()
                                         - mediaPlayer->property("position").toDouble()) < 1.0,
                      QStringLiteral("position=%1 slider=%2")
                          .arg(mediaPlayer->property("position").toLongLong())
                          .arg(seekSlider->property("value").toDouble()));

                QMetaObject::invokeMethod(recordingView, "togglePlay", Qt::DirectConnection);
                const bool playOk = waitFor([&] {
                    return recordingView->property("playing").toBool()
                        && mediaPlayer->property("playbackState").toInt() == 1;
                }, 60);
                QMetaObject::invokeMethod(recordingView, "togglePlay", Qt::DirectConnection);
                const bool pauseOk = waitFor([&] {
                    return !recordingView->property("playing").toBool();
                }, 60);
                check("recording_view_webm_play_pause_toggle", playOk && pauseOk,
                      QStringLiteral("play=%1 pause=%2 state=%3")
                          .arg(playOk).arg(pauseOk)
                          .arg(mediaPlayer->property("playbackState").toInt()));

                videoCore->setProperty(
                    "currentVideo",
                    QUrl::fromLocalFile(mediaRoot + QStringLiteral("/clip.mp4")));
                const bool mp4Loaded = waitFor([&] {
                    return !recordingView->property("hasAnimatedImage").toBool()
                        && recordingView->property("hasContent").toBool()
                        && mediaPlayer->property("hasVideo").toBool()
                        && mediaPlayer->property("duration").toLongLong() > 0;
                });
                check("recording_view_mp4_loads_media_player",
                      mp4Loaded && mediaPlayer->property("duration").toLongLong() >= 900
                          && seekSlider->property("visible").toBool(),
                      QStringLiteral("loaded=%1 duration=%2")
                          .arg(mp4Loaded).arg(mediaPlayer->property("duration").toLongLong()));
                check("recording_view_video_output_present",
                      countClass(videoRoot, QStringLiteral("VideoOutput")) >= 1
                          && countClass(videoRoot, QStringLiteral("AudioOutput")) >= 1,
                      QStringLiteral("videoOutput=%1 audioOutput=%2")
                          .arg(countClass(videoRoot, QStringLiteral("VideoOutput")))
                          .arg(countClass(videoRoot, QStringLiteral("AudioOutput"))));

                videoCore->setProperty(
                    "currentVideo",
                    QUrl::fromLocalFile(mediaRoot + QStringLiteral("/anim.gif")));
                const bool gifLoaded = waitFor([&] {
                    return recordingView->property("hasAnimatedImage").toBool()
                        && recordingView->property("hasContent").toBool();
                });
                const bool gifPlayingBefore = recordingView->property("playing").toBool();
                QMetaObject::invokeMethod(recordingView, "togglePlay", Qt::DirectConnection);
                pump(3);
                const bool gifPaused = !recordingView->property("playing").toBool();
                QMetaObject::invokeMethod(recordingView, "togglePlay", Qt::DirectConnection);
                pump(3);
                const bool gifResumed = recordingView->property("playing").toBool();
                check("recording_view_gif_uses_animated_image",
                      gifLoaded && !seekSlider->property("visible").toBool()
                          && gifPlayingBefore && gifPaused && gifResumed,
                      QStringLiteral("loaded=%1 sliderVisible=%2 playing=%3/%4/%5")
                          .arg(gifLoaded).arg(seekSlider->property("visible").toBool())
                          .arg(gifPlayingBefore).arg(gifPaused).arg(gifResumed));

                videoCore->setProperty(
                    "currentVideo",
                    QUrl::fromLocalFile(mediaRoot + QStringLiteral("/anim.webp")));
                const bool webpLoaded = waitFor([&] {
                    return recordingView->property("hasAnimatedImage").toBool()
                        && recordingView->property("hasContent").toBool();
                });
                check("recording_view_webp_uses_animated_image",
                      webpLoaded && !seekSlider->property("visible").toBool(),
                      QStringLiteral("loaded=%1 sliderVisible=%2")
                          .arg(webpLoaded).arg(seekSlider->property("visible").toBool()));

                videoCore->setProperty(
                    "currentVideo",
                    QUrl::fromLocalFile(mediaRoot + QStringLiteral("/clip.webm")));
                waitFor([&] {
                    return !recordingView->property("hasAnimatedImage").toBool()
                        && mediaPlayer->property("hasVideo").toBool();
                }, 80);
                QMetaObject::invokeMethod(videoCore, "setFakeRecording", Qt::DirectConnection,
                                          Q_ARG(bool, true));
                QMetaObject::invokeMethod(videoCore, "startRecording", Qt::DirectConnection,
                                          Q_ARG(int, 1), Q_ARG(bool, true));
                QMetaObject::invokeMethod(videoCore, "recordingTick", Qt::DirectConnection);
                pump(4);
                bool recordingHeadingOk = false;
                for (const QString &text : collectTexts(videoRoot)) {
                    if (text.startsWith(QStringLiteral("Recording:"))) {
                        recordingHeadingOk = true;
                        break;
                    }
                }
                check("recording_view_shows_recording_heading", recordingHeadingOk,
                      collectTexts(videoRoot).join(QStringLiteral("|")));
                QMetaObject::invokeMethod(videoCore, "setFakeRecording", Qt::DirectConnection,
                                          Q_ARG(bool, false));
            }
            videoCore->setProperty("videoMode", false);
            videoCore->setProperty("currentVideo", QUrl());
            pump(4);
        }
        videoViewer.close();
        pump(2);
    }

    // ---------------- OptionsHarness.qml ----------------
    CaptureWindow options;
    options.resize(640, 640);
    const bool optionsLoaded = options.loadPage(QStringLiteral("OptionsHarness.qml"), false, false);
    check("options_harness_load", optionsLoaded);
    if (optionsLoaded) {
        options.show();
        pump(6);
        QQuickItem *optionsRoot = options.overlayRoot();
        const QStringList optionTexts = collectTexts(optionsRoot);
        const QString joined = optionTexts.join(QStringLiteral("|"));
        check("options_capture_column",
              joined.contains(QStringLiteral("Take a new screenshot"))
                  && joined.contains(QStringLiteral("Screenshot Settings")),
              joined);
        check("options_record_column",
              joined.contains(QStringLiteral("Recording Settings"))
                  && joined.contains(QStringLiteral("Finish recording")),
              joined);
        check("options_shortcuts_textbox",
              joined.contains(QStringLiteral("Take Screenshot:"))
                  && joined.contains(QStringLiteral("Escape")),
              joined);
        check("options_new_screenshot_button",
              joined.contains(QStringLiteral("New Screenshot")),
              joined);
        check("options_help_button", joined.contains(QStringLiteral("Help")), joined);
        options.close();
        pump(2);
    }

    // ---------------- Menus reais (QMenu) ----------------
    {
        options.show();
        pump(4);
        QQmlEngine *menuEngine = options.engine();
        QObject *anchor = static_cast<QObject *>(options.overlayRoot());
        QObject *optionsMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("OptionsMenu"));
        check("menu_options_singleton", optionsMenu != nullptr);
        if (optionsMenu) {
            const bool invoked = QMetaObject::invokeMethod(
                optionsMenu, "popup", Q_ARG(QObject *, anchor));
            check("menu_options_popup_invokable", invoked);
            pump(6);
            check("menu_options_visible", optionsMenu->property("visible").toBool(),
                  optionsMenu->property("visible").toString());
            QMenu *menu = findSpectacleMenu(optionsMenu);
            check("menu_options_qmenu_created", menu != nullptr);
            QStringList actionTexts;
            QAction *pointerAction = nullptr;
            bool pointerCheckedBefore = false;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    actionTexts.append(action->text());
                    if (action->text() == QStringLiteral("Include mouse pointer") && !pointerAction) {
                        pointerAction = action;
                        pointerCheckedBefore = action->isChecked();
                    }
                }
            }
            check("menu_options_actions",
                  pointerAction != nullptr
                      && actionTexts.contains(QStringLiteral("Screenshot Settings"))
                      && actionTexts.contains(QStringLiteral("Recording Settings"))
                      && actionTexts.contains(QStringLiteral("Capture On Click")),
                  actionTexts.join(QStringLiteral("|")));
            if (pointerAction) {
                pointerAction->trigger();
            }
            pump(6);
            if (menu) {
                menu->hide();
            }
            pump(6);
            check("menu_options_closed_after_trigger",
                  !optionsMenu->property("visible").toBool(),
                  optionsMenu->property("visible").toString());
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu2 = findSpectacleMenu(optionsMenu);
            QAction *pointerAfter = nullptr;
            if (menu2) {
                for (QAction *action : menu2->actions()) {
                    if (action->text() == QStringLiteral("Include mouse pointer") && !pointerAfter) {
                        pointerAfter = action;
                    }
                }
            }
            check("menu_options_trigger_updates_settings",
                  pointerAfter && pointerAfter->isChecked() != pointerCheckedBefore,
                  QStringLiteral("before=%1 after=%2")
                      .arg(pointerCheckedBefore)
                      .arg(pointerAfter ? pointerAfter->isChecked() : false));
            optionsMenu->setProperty("visible", false);
            pump(4);
            check("menu_options_hidden_by_visible_false",
                  !optionsMenu->property("visible").toBool(),
                  optionsMenu->property("visible").toString());
            options.close();
            pump(2);
        }

        QObject *modeMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ScreenshotModeMenu"));
        check("menu_screenshot_modes_singleton", modeMenu != nullptr);
        if (modeMenu) {
            options.show();
            pump(4);
            QMetaObject::invokeMethod(modeMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu = findSpectacleMenu(modeMenu);
            QAction *activeWindow = nullptr;
            QStringList modeTexts;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    modeTexts.append(action->text());
                    if (action->text() == QStringLiteral("Active Window")) {
                        activeWindow = action;
                    }
                }
            }
            check("menu_screenshot_modes_actions",
                  activeWindow != nullptr
                      && modeTexts.contains(QStringLiteral("Rectangular Region"))
                      && modeTexts.contains(QStringLiteral("All Screens")),
                  modeTexts.join(QStringLiteral("|")));
            if (activeWindow) {
                activeWindow->trigger();
            }
            pump(6);
            QMetaObject::invokeMethod(modeMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu2 = findSpectacleMenu(modeMenu);
            bool activeChecked = false;
            if (menu2) {
                for (QAction *action : menu2->actions()) {
                    if (action->text() == QStringLiteral("Active Window")) {
                        activeChecked = action->isChecked();
                    }
                }
            }
            check("menu_screenshot_mode_trigger_sets_capture_mode", activeChecked);
            modeMenu->setProperty("visible", false);
            pump(4);
            QObject *menuSettings = menuEngine->singletonInstance<QObject *>(
                QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
            if (menuSettings) {
                menuSettings->setProperty("captureMode", 1);
                menuSettings->setProperty("includePointer", false);
            }
            options.close();
            pump(2);
        }

        QObject *exportMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ExportMenu"));
        check("menu_export_singleton", exportMenu != nullptr);
        if (exportMenu) {
            options.show();
            pump(4);
            QMetaObject::invokeMethod(exportMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu = findSpectacleMenu(exportMenu);
            QStringList exportTexts;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    exportTexts.append(action->text());
                }
            }
            check("menu_export_actions",
                  exportMenu->property("visible").toBool() && menu != nullptr
                      && exportTexts.contains(QStringLiteral("Open Default Screenshots Folder"))
                      && exportTexts.contains(QStringLiteral("Print…")),
                  exportTexts.join(QStringLiteral("|")));
            exportMenu->setProperty("visible", false);
            pump(4);
            options.close();
            pump(2);
        }
    }

    // ---------------- F7.7: Options (tooltips/delay/submenu) e Help completo ----------------
    {
        QQmlEngine *menuEngine = options.engine();
        QObject *menuSettings = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        if (menuSettings) {
            menuSettings->setProperty("captureOnClick", false);
            menuSettings->setProperty("captureDelay", 0.0);
        }
        options.setFlags(options.flags() | Qt::WindowStaysOnTopHint);
        options.show();
        pump(6);
        QObject *anchor = static_cast<QObject *>(options.overlayRoot());
        QObject *optionsMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("OptionsMenu"));
        QObject *helpMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("HelpMenu"));
        check("menu_help_singleton", helpMenu != nullptr);
        const auto delayWidgetAction = [](QMenu *menu) -> QWidgetAction * {
            if (!menu) {
                return nullptr;
            }
            for (QAction *action : menu->actions()) {
                if (auto *widgetAction = qobject_cast<QWidgetAction *>(action)) {
                    QWidget *widget = widgetAction->defaultWidget();
                    if (widget
                        && (widget->findChild<QDoubleSpinBox *>(
                                QStringLiteral("spectacleDelaySpinBox"))
                            || qobject_cast<QDoubleSpinBox *>(widget))) {
                        return widgetAction;
                    }
                }
            }
            return nullptr;
        };
        const auto delaySpin = [](QMenu *menu) -> QDoubleSpinBox * {
            if (!menu) {
                return nullptr;
            }
            for (QAction *action : menu->actions()) {
                if (auto *widgetAction = qobject_cast<QWidgetAction *>(action)) {
                    QWidget *widget = widgetAction->defaultWidget();
                    if (!widget) {
                        continue;
                    }
                    if (auto *spin = widget->findChild<QDoubleSpinBox *>(
                            QStringLiteral("spectacleDelaySpinBox"))) {
                        return spin;
                    }
                }
            }
            return nullptr;
        };
        if (optionsMenu) {
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu = findSpectacleMenu(optionsMenu);
            QAction *screenPointer = nullptr;
            QAction *videoPointer = nullptr;
            QAction *decorations = nullptr;
            QAction *shadow = nullptr;
            QAction *quitAfter = nullptr;
            QAction *systemAudio = nullptr;
            QAction *microphone = nullptr;
            QAction *captureOnClick = nullptr;
            QAction *configure = nullptr;
            QAction *helpSubmenuAction = nullptr;
            QStringList optionsTexts;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    const QString text = action->text();
                    if (text.isEmpty()) {
                        continue;
                    }
                    optionsTexts.append(text);
                    if (text == QStringLiteral("Include mouse pointer")) {
                        if (!screenPointer) {
                            screenPointer = action;
                        } else if (!videoPointer) {
                            videoPointer = action;
                        }
                    } else if (text == QStringLiteral("Include window titlebar and borders")) {
                        decorations = action;
                    } else if (text == QStringLiteral("Include window shadow")) {
                        shadow = action;
                    } else if (text == QStringLiteral("Quit after manual Save or Copy")) {
                        quitAfter = action;
                    } else if (text == QStringLiteral("Record system audio")) {
                        systemAudio = action;
                    } else if (text == QStringLiteral("Record microphone")) {
                        microphone = action;
                    } else if (text == QStringLiteral("Capture On Click")) {
                        captureOnClick = action;
                    } else if (text == QStringLiteral("Configure Spectacle…")) {
                        configure = action;
                    } else if (text == QStringLiteral("Help")) {
                        helpSubmenuAction = action;
                    }
                }
            }
            check("menu_options_tooltips_visible", menu && menu->toolTipsVisible());
            check("menu_options_screenshot_tooltips",
                  screenPointer && decorations && shadow && quitAfter
                      && screenPointer->toolTip()
                          == QStringLiteral("Show the mouse cursor in the screenshot image")
                      && decorations->toolTip()
                          == QStringLiteral("Show the window title bar, the minimize/maximize/close buttons, and the window border")
                      && shadow->toolTip() == QStringLiteral("Show the window shadow")
                      && quitAfter->toolTip()
                          == QStringLiteral("Quit Spectacle after manually saving or copying the image"),
                  QStringLiteral("pointer=%1 decorations=%2 shadow=%3 quit=%4")
                      .arg(screenPointer ? screenPointer->toolTip() : QStringLiteral("missing"),
                           decorations ? decorations->toolTip() : QStringLiteral("missing"),
                           shadow ? shadow->toolTip() : QStringLiteral("missing"),
                           quitAfter ? quitAfter->toolTip() : QStringLiteral("missing")));
            check("menu_options_recording_tooltips",
                  videoPointer && systemAudio && microphone
                      && videoPointer->toolTip() == QStringLiteral("Show the mouse cursor in the recording")
                      && systemAudio->toolTip()
                          == QStringLiteral("Include the audio that is currently playing on the system in the recording")
                      && microphone->toolTip()
                          == QStringLiteral("Include audio from the default microphone in the recording"),
                  QStringLiteral("pointer=%1 audio=%2 mic=%3")
                      .arg(videoPointer ? videoPointer->toolTip() : QStringLiteral("missing"),
                           systemAudio ? systemAudio->toolTip() : QStringLiteral("missing"),
                           microphone ? microphone->toolTip() : QStringLiteral("missing")));
            check("menu_options_configure_and_submenu",
                  configure != nullptr && helpSubmenuAction != nullptr
                      && helpSubmenuAction->menu() != nullptr,
                  optionsTexts.join(QStringLiteral("|")));
            QStringList helpSubmenuTexts;
            if (helpSubmenuAction && helpSubmenuAction->menu()) {
                for (QAction *action : helpSubmenuAction->menu()->actions()) {
                    if (!action->isSeparator() && !action->text().isEmpty()) {
                        helpSubmenuTexts.append(action->text());
                    }
                }
            }
            check("menu_options_help_submenu_actions",
                  helpSubmenuTexts.contains(QStringLiteral("Spectacle Handbook"))
                      && helpSubmenuTexts.contains(QStringLiteral("What's This?"))
                      && helpSubmenuTexts.contains(QStringLiteral("Report Bug…"))
                      && helpSubmenuTexts.contains(QStringLiteral("Switch Application Language…"))
                      && helpSubmenuTexts.contains(QStringLiteral("About Spectacle…"))
                      && helpSubmenuTexts.contains(QStringLiteral("About KDE…")),
                  helpSubmenuTexts.join(QStringLiteral("|")));

            QDoubleSpinBox *spin = delaySpin(menu);
            check("menu_options_delay_spinbox",
                  spin != nullptr && spin->decimals() == 1 && spin->minimum() == 0.0
                      && spin->maximum() == 999.0 && spin->singleStep() == 1.0
                      && spin->specialValueText() == QStringLiteral("No Delay")
                      && spin->text() == QStringLiteral("No Delay"),
                  spin ? QStringLiteral("decimals=%1 min=%2 max=%3 step=%4 special=%5 text=%6")
                             .arg(spin->decimals())
                             .arg(spin->minimum())
                             .arg(spin->maximum())
                             .arg(spin->singleStep())
                             .arg(spin->specialValueText(), spin->text())
                       : QStringLiteral("missing"));
            bool hasDelayLabel = false;
            if (QWidgetAction *delayAction = delayWidgetAction(menu)) {
                if (QWidget *container = delayAction->defaultWidget()) {
                    for (QLabel *label : container->findChildren<QLabel *>()) {
                        if (label->text() == QStringLiteral("Delay:")) {
                            hasDelayLabel = true;
                        }
                    }
                }
            }
            check("menu_options_delay_label", hasDelayLabel);
            if (spin) {
                spin->setValue(1.5);
                pump(4);
                const double synced =
                    menuSettings ? menuSettings->property("captureDelay").toDouble() : -1.0;
                check("menu_options_delay_updates_settings", std::abs(synced - 1.5) < 0.001,
                      QString::number(synced));
                spin->setValue(0.0);
                pump(2);
            }
            if (captureOnClick) {
                captureOnClick->trigger();
                pump(8);
                QMenu *menuAfter = findSpectacleMenu(optionsMenu);
                check("menu_options_checkable_keeps_open",
                      optionsMenu->property("visible").toBool() && menuAfter != nullptr
                          && menuAfter->isVisible(),
                      QStringLiteral("visible=%1")
                          .arg(optionsMenu->property("visible").toBool()));
                QDoubleSpinBox *spinAfter = delaySpin(menuAfter);
                QWidgetAction *delayActionAfter = delayWidgetAction(menuAfter);
                const bool delayDisabled = delayActionAfter != nullptr
                    && !delayActionAfter->isEnabled()
                    && delayActionAfter->defaultWidget()
                    && !delayActionAfter->defaultWidget()->isEnabled();
                check("menu_options_delay_disabled_with_on_click",
                      spinAfter != nullptr && !spinAfter->isEnabled() && delayDisabled,
                      QStringLiteral("exists=%1 enabled=%2")
                          .arg(spinAfter != nullptr)
                          .arg(spinAfter ? spinAfter->isEnabled() : false));
                QAction *onClickAgain = nullptr;
                if (menuAfter) {
                    for (QAction *action : menuAfter->actions()) {
                        if (action->text() == QStringLiteral("Capture On Click")) {
                            onClickAgain = action;
                        }
                    }
                }
                check("menu_options_on_click_still_checked",
                      onClickAgain && onClickAgain->isChecked());
                if (onClickAgain) {
                    onClickAgain->trigger();
                    pump(8);
                }
                QMenu *menuBack = findSpectacleMenu(optionsMenu);
                QDoubleSpinBox *spinBack = delaySpin(menuBack);
                check("menu_options_delay_reenabled",
                      spinBack != nullptr && spinBack->isEnabled());
                if (menuBack) {
                    menuBack->hide();
                }
                pump(4);
                optionsMenu->setProperty("visible", false);
                pump(2);
            } else if (menu) {
                menu->hide();
                pump(4);
                optionsMenu->setProperty("visible", false);
                pump(2);
            }
            if (menuSettings) {
                menuSettings->setProperty("captureOnClick", false);
                menuSettings->setProperty("captureDelay", 0.0);
            }
        }

        if (helpMenu) {
            QMetaObject::invokeMethod(helpMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu = findSpectacleMenu(helpMenu);
            QStringList helpTexts;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    if (!action->isSeparator() && !action->text().isEmpty()) {
                        helpTexts.append(action->text());
                    }
                }
            }
            check("menu_help_actions",
                  helpTexts.contains(QStringLiteral("Spectacle Handbook"))
                      && helpTexts.contains(QStringLiteral("What's This?"))
                      && helpTexts.contains(QStringLiteral("Report Bug…"))
                      && helpTexts.contains(QStringLiteral("Switch Application Language…"))
                      && helpTexts.contains(QStringLiteral("About Spectacle…"))
                      && helpTexts.contains(QStringLiteral("About KDE…")),
                  helpTexts.join(QStringLiteral("|")));

            QAction *aboutAction = nullptr;
            if (menu) {
                for (QAction *action : menu->actions()) {
                    if (action->text() == QStringLiteral("About Spectacle…")) {
                        aboutAction = action;
                    }
                }
            }
            if (aboutAction) {
                aboutAction->trigger();
            }
            QPointer<QMessageBox> aboutDialog;
            for (int i = 0; i < 30 && !aboutDialog; ++i) {
                pump(2);
                for (QWidget *widget : QApplication::topLevelWidgets()) {
                    auto *box = qobject_cast<QMessageBox *>(widget);
                    if (box && box->windowTitle() == QStringLiteral("About Spectacle")) {
                        aboutDialog = box;
                        break;
                    }
                }
            }
            check("menu_help_about_dialog", aboutDialog != nullptr);
            if (aboutDialog) {
                QWindow *transient = aboutDialog->windowHandle()
                    ? aboutDialog->windowHandle()->transientParent()
                    : nullptr;
                check("menu_help_dialog_transient_parent",
                      transient == static_cast<QWindow *>(&options),
                      QStringLiteral("transient=%1")
                          .arg(reinterpret_cast<quintptr>(transient), 0, 16));
                check("menu_help_dialog_topmost",
                      aboutDialog->windowFlags().testFlag(Qt::WindowStaysOnTopHint));
                aboutDialog->close();
                pump(6);
            }

            QMetaObject::invokeMethod(helpMenu, "popup", Q_ARG(QObject *, anchor));
            pump(6);
            QMenu *menu2 = findSpectacleMenu(helpMenu);
            QAction *langAction = nullptr;
            if (menu2) {
                for (QAction *action : menu2->actions()) {
                    if (action->text() == QStringLiteral("Switch Application Language…")) {
                        langAction = action;
                    }
                }
            }
            if (langAction) {
                langAction->trigger();
            }
            QPointer<QDialog> langDialog;
            for (int i = 0; i < 30 && !langDialog; ++i) {
                pump(2);
                for (QWidget *widget : QApplication::topLevelWidgets()) {
                    if (widget->objectName() == QStringLiteral("spectacleSwitchLanguageDialog")) {
                        langDialog = qobject_cast<QDialog *>(widget);
                        break;
                    }
                }
            }
            check("menu_help_switch_language_dialog", langDialog != nullptr);
            if (langDialog) {
                QComboBox *combo = langDialog->findChild<QComboBox *>(
                    QStringLiteral("spectacleLanguageCombo"));
                QWindow *transient = langDialog->windowHandle()
                    ? langDialog->windowHandle()->transientParent()
                    : nullptr;
                check("menu_help_switch_language_content",
                      combo != nullptr && combo->count() >= 1
                          && transient == static_cast<QWindow *>(&options),
                      QStringLiteral("combo=%1 count=%2 transient=%3")
                          .arg(combo != nullptr)
                          .arg(combo ? combo->count() : 0)
                          .arg(reinterpret_cast<quintptr>(transient), 0, 16));
                langDialog->close();
                pump(6);
            }

            if (optionsMenu) {
                QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, anchor));
                pump(6);
                QMenu *optsMenu = findSpectacleMenu(optionsMenu);
                QAction *helpAction = nullptr;
                if (optsMenu) {
                    for (QAction *action : optsMenu->actions()) {
                        if (action->text() == QStringLiteral("Help")) {
                            helpAction = action;
                        }
                    }
                }
                QAction *whatsThis = nullptr;
                if (helpAction && helpAction->menu()) {
                    for (QAction *action : helpAction->menu()->actions()) {
                        if (action->text() == QStringLiteral("What's This?")) {
                            whatsThis = action;
                        }
                    }
                }
                if (whatsThis) {
                    whatsThis->trigger();
                }
                pump(6);
                check("menu_help_submenu_whats_this", QWhatsThis::inWhatsThisMode());
                if (QWhatsThis::inWhatsThisMode()) {
                    QWhatsThis::leaveWhatsThisMode();
                }
                pump(2);
                if (optsMenu) {
                    optsMenu->hide();
                }
                pump(2);
                optionsMenu->setProperty("visible", false);
                pump(2);
            }
        }
        options.close();
        pump(2);
    }

    // ---------------- F7.8: MNU-01 popup, MNU-09/10 modos, MNU-26 contexto de texto ----------------
    {
        QQmlEngine *menuEngine = options.engine();
        QObject *menuSettings = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        QObject *core = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
        options.resize(640, 640);
        options.setFlags(options.flags() & ~Qt::WindowStaysOnTopHint);
        options.show();
        pump(6);
        QQuickItem *rootItem = qobject_cast<QQuickItem *>(options.overlayRoot());
        QQuickItem *probeAnchor = new QQuickItem(rootItem);
        probeAnchor->setWidth(90);
        probeAnchor->setHeight(30);
        probeAnchor->setX(10);
        probeAnchor->setY(12);

        QObject *optionsMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("OptionsMenu"));
        if (optionsMenu) {
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, probeAnchor));
            pump(8);
            QMenu *menu = findSpectacleMenu(optionsMenu);
            const QPoint anchorPoint =
                probeAnchor->mapToGlobal(QPointF(0, probeAnchor->height())).toPoint();
            const QRect screenRect = options.screen() ? options.screen()->geometry() : QRect();
            QPoint expected = anchorPoint;
            if (menu && screenRect.isValid()) {
                const QSize hint = menu->sizeHint();
                if (expected.y() + hint.height() > screenRect.bottom()) {
                    expected.setY(expected.y() - int(probeAnchor->height()) - hint.height());
                }
                if (expected.x() + hint.width() > screenRect.right()) {
                    expected.setX(expected.x() - hint.width() + int(probeAnchor->width()));
                }
            }
            check("menu_popup_anchor_position",
                  menu && menu->isVisible() && menu->pos() == expected
                      && menu->windowHandle() != nullptr
                      && menu->windowHandle()->transientParent()
                          == static_cast<QWindow *>(&options),
                  QStringLiteral("visible=%1 pos=%2,%3 expected=%4,%5 screen=%6x%7 hint=%8x%9")
                      .arg(menu && menu->isVisible())
                      .arg(menu ? menu->x() : -1).arg(menu ? menu->y() : -1)
                      .arg(expected.x()).arg(expected.y())
                      .arg(screenRect.width()).arg(screenRect.height())
                      .arg(menu ? menu->sizeHint().width() : -1)
                      .arg(menu ? menu->sizeHint().height() : -1));

            probeAnchor->setX(rootItem->width() - 50);
            probeAnchor->setY(rootItem->height() - 25);
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, probeAnchor));
            pump(8);
            QMenu *overflowMenu = findSpectacleMenu(optionsMenu);
            const QPoint overflowPoint =
                probeAnchor->mapToGlobal(QPointF(0, probeAnchor->height())).toPoint();
            QPoint overflowExpected = overflowPoint;
            if (overflowMenu && screenRect.isValid()) {
                const QSize hint = overflowMenu->sizeHint();
                if (overflowExpected.y() + hint.height() > screenRect.bottom()) {
                    overflowExpected.setY(
                        overflowExpected.y() - int(probeAnchor->height()) - hint.height());
                }
                if (overflowExpected.x() + hint.width() > screenRect.right()) {
                    overflowExpected.setX(
                        overflowExpected.x() - hint.width() + int(probeAnchor->width()));
                }
            }
            check("menu_popup_overflow_repositions",
                  overflowMenu && overflowMenu->isVisible()
                      && overflowMenu->pos() == overflowExpected
                      && overflowExpected != overflowPoint,
                  QStringLiteral("pos=%1,%2 expected=%3,%4 anchor=%5,%6 screen=%7x%8")
                      .arg(overflowMenu ? overflowMenu->x() : -1)
                      .arg(overflowMenu ? overflowMenu->y() : -1)
                      .arg(overflowExpected.x()).arg(overflowExpected.y())
                      .arg(overflowPoint.x()).arg(overflowPoint.y())
                      .arg(screenRect.width()).arg(screenRect.height()));

            if (overflowMenu) {
                QTest::mouseClick(&options, Qt::LeftButton, Qt::NoModifier, QPoint(4, 4), 5);
                pump(8);
            }
            QMenu *afterClickMenu = findSpectacleMenu(optionsMenu);
            check("menu_popup_closes_on_outside_click",
                  optionsMenu && !optionsMenu->property("visible").toBool()
                      && (!afterClickMenu || !afterClickMenu->isVisible()),
                  QStringLiteral("visible=%1")
                      .arg(optionsMenu ? optionsMenu->property("visible").toBool() : true));
            if (afterClickMenu) {
                afterClickMenu->hide();
            }
            optionsMenu->setProperty("visible", false);
            pump(4);

            probeAnchor->setX(10);
            probeAnchor->setY(12);
            qputenv("SPECTACLE_MENU_FORCE_WAYLAND", "1");
            QMetaObject::invokeMethod(optionsMenu, "popup", Q_ARG(QObject *, probeAnchor));
            pump(8);
            QMenu *waylandMenu = findSpectacleMenu(optionsMenu);
            QWindow *waylandHandle = waylandMenu ? waylandMenu->windowHandle() : nullptr;
            const QRect anchorRect = waylandHandle
                ? waylandHandle->property("_q_waylandPopupAnchorRect").toRect()
                : QRect();
            const QRect expectedAnchorRect =
                QRectF{probeAnchor->mapToScene(QPointF(0, 0)), probeAnchor->size()}.toRect();
            const int anchorEdge =
                waylandHandle ? waylandHandle->property("_q_waylandPopupAnchor").toInt() : 0;
            const int gravity =
                waylandHandle ? waylandHandle->property("_q_waylandPopupGravity").toInt() : 0;
            const uint adjustment = waylandHandle
                ? waylandHandle->property("_q_waylandPopupConstraintAdjustment").toUInt()
                : 0;
            check("menu_popup_wayland_props",
                  waylandMenu && waylandMenu->isVisible() && waylandHandle
                      && anchorRect == expectedAnchorRect
                      && anchorEdge == int(Qt::BottomEdge | Qt::LeftEdge)
                      && gravity == int(Qt::BottomEdge | Qt::RightEdge)
                      && adjustment == (1u | 8u),
                  QStringLiteral("rect=%1,%2 %3x%4 expected=%5,%6 %7x%8 anchor=%9 gravity=%10 adjust=%11")
                      .arg(anchorRect.x()).arg(anchorRect.y())
                      .arg(anchorRect.width()).arg(anchorRect.height())
                      .arg(expectedAnchorRect.x()).arg(expectedAnchorRect.y())
                      .arg(expectedAnchorRect.width()).arg(expectedAnchorRect.height())
                      .arg(anchorEdge).arg(gravity).arg(adjustment));
            qunsetenv("SPECTACLE_MENU_FORCE_WAYLAND");
            if (waylandMenu) {
                waylandMenu->hide();
            }
            pump(4);
            optionsMenu->setProperty("visible", false);
            pump(2);
        }

        // MNU-09/10: menus de modos com atalhos globais + ação real.
        qputenv("SPECTACLE_SHORTCUTS_DEFAULTS_ONLY", "1");
        QObject *screenshotMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ScreenshotModeMenu"));
        QObject *recordingMenu = menuEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("RecordingModeMenu"));
        if (menuSettings) {
            menuSettings->setProperty("captureMode", 1);
            menuSettings->setProperty("videoIncludePointer", false);
        }
        if (screenshotMenu) {
            QMetaObject::invokeMethod(screenshotMenu, "popup", Q_ARG(QObject *, probeAnchor));
            pump(8);
            QMenu *modeMenu = findSpectacleMenu(screenshotMenu);
            QAction *regionAction = nullptr;
            QAction *allScreensAction = nullptr;
            QAction *activeWindowAction = nullptr;
            if (modeMenu) {
                for (QAction *action : modeMenu->actions()) {
                    if (action->text() == QStringLiteral("Rectangular Region")) {
                        regionAction = action;
                    } else if (action->text() == QStringLiteral("All Screens")) {
                        allScreensAction = action;
                    } else if (action->text() == QStringLiteral("Active Window")) {
                        activeWindowAction = action;
                    }
                }
            }
            const auto shortcutText = [](QAction *action) {
                return action && !action->shortcuts().isEmpty()
                    ? action->shortcuts().constFirst().toString(QKeySequence::PortableText)
                    : QString();
            };
            check("menu_screenshot_mode_shortcuts",
                  regionAction && allScreensAction && activeWindowAction
                      && shortcutText(regionAction) == QStringLiteral("Meta+Shift+Print")
                      && shortcutText(allScreensAction) == QStringLiteral("Shift+Print")
                      && shortcutText(activeWindowAction) == QStringLiteral("Meta+Print"),
                  QStringLiteral("region=%1 all=%2 active=%3")
                      .arg(shortcutText(regionAction), shortcutText(allScreensAction),
                           shortcutText(activeWindowAction)));
            if (activeWindowAction) {
                activeWindowAction->trigger();
            }
            pump(6);
            check("menu_screenshot_mode_trigger_saves_capture_mode",
                  menuSettings && menuSettings->property("captureMode").toInt() == 4,
                  QStringLiteral("captureMode=%1")
                      .arg(menuSettings ? menuSettings->property("captureMode").toInt() : -1));
            if (modeMenu) {
                modeMenu->hide();
            }
            pump(2);
            screenshotMenu->setProperty("visible", false);
            pump(2);
        }
        if (recordingMenu && core) {
            spectacle_qt_core_set_fake_recording(true);
            pump(4);
            check("menu_recording_fake_enabled", spectacle_qt_core_recording_state() == 0,
                  QStringLiteral("state=%1").arg(spectacle_qt_core_recording_state()));
            QMetaObject::invokeMethod(recordingMenu, "popup", Q_ARG(QObject *, probeAnchor));
            pump(8);
            QMenu *recMenu = findSpectacleMenu(recordingMenu);
            QAction *regionRec = nullptr;
            QAction *screenRec = nullptr;
            QAction *windowRec = nullptr;
            if (recMenu) {
                for (QAction *action : recMenu->actions()) {
                    if (action->text() == QStringLiteral("Rectangular Region")) {
                        regionRec = action;
                    } else if (action->text() == QStringLiteral("Full Screen")) {
                        screenRec = action;
                    } else if (action->text() == QStringLiteral("Window")) {
                        windowRec = action;
                    }
                }
            }
            const auto shortcutText = [](QAction *action) {
                return action && !action->shortcuts().isEmpty()
                    ? action->shortcuts().constFirst().toString(QKeySequence::PortableText)
                    : QString();
            };
            const int regionShortcutCount = regionRec ? int(regionRec->shortcuts().size()) : 0;
            check("menu_recording_mode_shortcuts",
                  regionRec && screenRec && windowRec
                      && shortcutText(regionRec) == QStringLiteral("Meta+Shift+R")
                      && regionShortcutCount == 2
                      && shortcutText(screenRec) == QStringLiteral("Meta+Alt+R")
                      && shortcutText(windowRec) == QStringLiteral("Meta+Ctrl+R"),
                  QStringLiteral("region=%1 count=%2 screen=%3 window=%4")
                      .arg(shortcutText(regionRec)).arg(regionShortcutCount)
                      .arg(shortcutText(screenRec), shortcutText(windowRec)));
            if (screenRec) {
                screenRec->trigger();
            }
            pump(8);
            check("menu_recording_mode_trigger_starts_recording",
                  spectacle_qt_core_recording_state() == 1,
                  QStringLiteral("state=%1").arg(spectacle_qt_core_recording_state()));
            spectacle_qt_core_finish_recording();
            pump(6);
            spectacle_qt_core_set_fake_recording(false);
            pump(4);
            if (recMenu) {
                recMenu->hide();
            }
            pump(2);
            recordingMenu->setProperty("visible", false);
            pump(2);
        }

        // MNU-26: menu de contexto de texto (ações, clipboard, delete, readOnly).
        {
            QQmlComponent component(menuEngine);
            component.setData(
                "import QtQuick\n"
                "TextEdit { width: 160; height: 36; text: \"Hello Spectacle\"; selectByMouse: true }\n",
                QUrl(QStringLiteral("qrc:/text-context-probe.qml")));
            QObject *created = component.create();
            QQuickItem *editor = qobject_cast<QQuickItem *>(created);
            check("text_context_editor_created", editor != nullptr, component.errorString());
            if (editor) {
                QQmlEngine::setObjectOwnership(editor, QQmlEngine::CppOwnership);
                editor->setParentItem(rootItem);
                editor->setX(20);
                editor->setY(20);
                QObject *textMenu = menuEngine->singletonInstance<QObject *>(
                    QStringLiteral("org.kde.spectacle.private"), QStringLiteral("TextContextMenu"));
                if (textMenu) {
                    QMetaObject::invokeMethod(editor, "selectAll");
                    pump(2);
                    QMetaObject::invokeMethod(textMenu, "popup", Q_ARG(QObject *, editor));
                    pump(8);
                    QMenu *textQMenu = findSpectacleMenu(textMenu);
                    QAction *undoAction = nullptr;
                    QAction *redoAction = nullptr;
                    QAction *cutAction = nullptr;
                    QAction *copyAction = nullptr;
                    QAction *pasteAction = nullptr;
                    QAction *deleteAction = nullptr;
                    QAction *selectAllAction = nullptr;
                    QStringList textActionLabels;
                    if (textQMenu) {
                        for (QAction *action : textQMenu->actions()) {
                            if (action->isSeparator()) {
                                continue;
                            }
                            textActionLabels.append(action->text());
                            if (action->text() == QStringLiteral("Undo")) {
                                undoAction = action;
                            } else if (action->text() == QStringLiteral("Redo")) {
                                redoAction = action;
                            } else if (action->text() == QStringLiteral("Cut")) {
                                cutAction = action;
                            } else if (action->text() == QStringLiteral("Copy")) {
                                copyAction = action;
                            } else if (action->text() == QStringLiteral("Paste")) {
                                pasteAction = action;
                            } else if (action->text() == QStringLiteral("Delete")) {
                                deleteAction = action;
                            } else if (action->text() == QStringLiteral("Select All")) {
                                selectAllAction = action;
                            }
                        }
                    }
                    check("text_context_menu_actions",
                          textQMenu && undoAction && redoAction && cutAction && copyAction
                              && pasteAction && deleteAction && selectAllAction,
                          textActionLabels.join(QStringLiteral("|")));
                    check("text_context_menu_selection_state",
                          copyAction && copyAction->isEnabled() && cutAction
                              && cutAction->isEnabled() && deleteAction
                              && deleteAction->isEnabled() && selectAllAction
                              && selectAllAction->isEnabled() && undoAction
                              && !undoAction->isEnabled() && redoAction
                              && !redoAction->isEnabled(),
                          QStringLiteral("copy=%1 cut=%2 del=%3 sel=%4 undo=%5")
                              .arg(copyAction ? copyAction->isEnabled() : false)
                              .arg(cutAction ? cutAction->isEnabled() : false)
                              .arg(deleteAction ? deleteAction->isEnabled() : false)
                              .arg(selectAllAction ? selectAllAction->isEnabled() : false)
                              .arg(undoAction ? undoAction->isEnabled() : false));
                    if (copyAction) {
                        copyAction->trigger();
                    }
                    pump(4);
                    const QString clipboardText = QGuiApplication::clipboard()->text();
                    check("text_context_menu_copy", clipboardText == QStringLiteral("Hello Spectacle"),
                          clipboardText);
                    if (deleteAction) {
                        deleteAction->trigger();
                    }
                    pump(4);
                    check("text_context_menu_delete",
                          editor->property("text").toString().isEmpty(),
                          editor->property("text").toString());
                    if (textQMenu) {
                        textQMenu->hide();
                    }
                    pump(4);
                    editor->setProperty("readOnly", true);
                    editor->setProperty("text", QStringLiteral("Somente leitura"));
                    QMetaObject::invokeMethod(editor, "selectAll");
                    pump(2);
                    QMetaObject::invokeMethod(textMenu, "popup", Q_ARG(QObject *, editor));
                    pump(8);
                    QMenu *roMenu = findSpectacleMenu(textMenu);
                    QAction *roUndo = nullptr;
                    QAction *roRedo = nullptr;
                    QAction *roCut = nullptr;
                    QAction *roPaste = nullptr;
                    QAction *roDelete = nullptr;
                    QAction *roCopy = nullptr;
                    QAction *roSelect = nullptr;
                    if (roMenu) {
                        for (QAction *action : roMenu->actions()) {
                            if (action->text() == QStringLiteral("Undo")) roUndo = action;
                            else if (action->text() == QStringLiteral("Redo")) roRedo = action;
                            else if (action->text() == QStringLiteral("Cut")) roCut = action;
                            else if (action->text() == QStringLiteral("Paste")) roPaste = action;
                            else if (action->text() == QStringLiteral("Delete")) roDelete = action;
                            else if (action->text() == QStringLiteral("Copy")) roCopy = action;
                            else if (action->text() == QStringLiteral("Select All")) roSelect = action;
                        }
                    }
                    check("text_context_menu_readonly",
                          roMenu && roUndo && !roUndo->isVisible()
                              && roRedo && !roRedo->isVisible()
                              && roCut && !roCut->isVisible()
                              && roPaste && !roPaste->isVisible()
                              && roDelete && !roDelete->isVisible()
                              && roCopy && roCopy->isVisible() && roCopy->isEnabled()
                              && roSelect && roSelect->isVisible() && roSelect->isEnabled(),
                          QStringLiteral("undo=%1 cut=%2 paste=%3 del=%4 copy=%5 sel=%6")
                              .arg(roUndo ? roUndo->isVisible() : false)
                              .arg(roCut ? roCut->isVisible() : false)
                              .arg(roPaste ? roPaste->isVisible() : false)
                              .arg(roDelete ? roDelete->isVisible() : false)
                              .arg(roCopy ? roCopy->isVisible() : false)
                              .arg(roSelect ? roSelect->isVisible() : false));
                    if (roMenu) {
                        roMenu->hide();
                    }
                    pump(4);
                    textMenu->setProperty("visible", false);
                    pump(2);
                }
                editor->setParentItem(nullptr);
                editor->deleteLater();
                pump(4);
            }
        }
        qunsetenv("SPECTACLE_SHORTCUTS_DEFAULTS_ONLY");
        if (probeAnchor) {
            delete probeAnchor;
        }
        options.close();
        pump(2);
    }

    // UIV-36: erro de captura em GUI sem janela visível abre o DialogPage com
    // mensagem inline de erro (sem QMessageBox modal); exige viewer/dialog criado.
    {
        CaptureWindow::closeAll();
        pump(6);
        auto countVisibleNormalWindows = [&]() {
            int count = 0;
            for (QWindow *window : QGuiApplication::topLevelWindows()) {
                if (!window || !window->isVisible()) {
                    continue;
                }
                if (window->type() == Qt::Popup || window->type() == Qt::ToolTip) {
                    continue;
                }
                const auto flags = window->flags() & Qt::WindowType_Mask;
                if (flags == Qt::Window || flags == Qt::Dialog) {
                    ++count;
                }
            }
            return count;
        };
        const int visibleBefore = countVisibleNormalWindows();
        QObject *inlineModel = vEngine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("InlineMessageModel"));
        if (inlineModel) {
            QMetaObject::invokeMethod(inlineModel, "clear", Qt::DirectConnection);
        }
        pump(3);
        const QString errorText = QStringLiteral("Falha de captura simulada para probe");
        spectacle_qt_main_show_error_message(errorText, 0);
        const bool windowShown = waitUntil([&]() {
            return countVisibleNormalWindows() > visibleBefore;
        }, 120);
        pump(4);
        int messageCount = 0;
        QString messageText;
        int messageType = -1;
        if (inlineModel) {
            messageCount = inlineModel->property("count").toInt();
            QMetaObject::invokeMethod(inlineModel, "textAt", Qt::DirectConnection,
                                      Q_RETURN_ARG(QString, messageText),
                                      Q_ARG(int, 0));
            QMetaObject::invokeMethod(inlineModel, "typeAt", Qt::DirectConnection,
                                      Q_RETURN_ARG(int, messageType),
                                      Q_ARG(int, 0));
        }
        CaptureWindow *errorWindow = nullptr;
        for (CaptureWindow *candidate : CaptureWindow::instances()) {
            if (candidate->isVisible() && candidate->mode() == CaptureWindow::Dialog) {
                errorWindow = candidate;
                break;
            }
        }
        const QString expectedDialogTitle =
            QGuiApplication::applicationDisplayName().isEmpty()
            ? QCoreApplication::applicationName()
            : QGuiApplication::applicationDisplayName();
        check("main_error_opens_dialog_with_inline_error",
              visibleBefore == 0 && windowShown && errorWindow != nullptr
                  && errorWindow->title() == expectedDialogTitle
                  && messageCount == 1 && messageText == errorText && messageType == 2,
              QStringLiteral("visibleBefore=%1 shown=%2 dialog=%3 title=[%4] count=%5 type=%6 text=[%7]")
                  .arg(visibleBefore).arg(windowShown).arg(errorWindow != nullptr)
                  .arg(errorWindow ? errorWindow->title() : QStringLiteral("?"))
                  .arg(messageCount).arg(messageType).arg(messageText));
        if (inlineModel) {
            QMetaObject::invokeMethod(inlineModel, "clear", Qt::DirectConnection);
        }
        CaptureWindow::closeAll();
        pump(4);
    }

    qInfo().noquote() << "PAGES_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
