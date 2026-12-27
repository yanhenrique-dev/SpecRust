#include "menu_shim.h"
#include "core_factory.h"

#include <QAction>
#include <QApplication>
#include <QHash>
#include <QDoubleSpinBox>
#include <QHBoxLayout>
#include <QLabel>
#include <QIcon>
#include <QMenu>
#include <QWidgetAction>
#include <QMetaObject>
#include <QPointer>
#include <QQuickItem>
#include <QKeySequence>
#include <QQuickWindow>
#include <QScreen>
#include <QWindow>
#include <QTimer>

namespace {
QHash<QObject *, QPointer<QMenu>> g_ownerMenus;
QPointer<QWindow> g_lastAnchorWindow;

QList<QKeySequence> parseShortcutList(const QString &text)
{
    QList<QKeySequence> shortcuts;
    const QStringList parts = text.split(QStringLiteral(", "), Qt::SkipEmptyParts);
    for (const QString &part : parts) {
        const QKeySequence sequence =
            QKeySequence::fromString(part.trimmed(), QKeySequence::PortableText);
        if (!sequence.isEmpty()) {
            shortcuts.append(sequence);
        }
    }
    return shortcuts;
}

QMenu *findMenu(QObject *owner)
{
    if (!owner) {
        return nullptr;
    }
    auto it = g_ownerMenus.find(owner);
    if (it != g_ownerMenus.end()) {
        if (it.value()) {
            return it.value();
        }
        g_ownerMenus.erase(it);
    }
    return nullptr;
}

void invokeEditorMethod(QObject *editor, const QString &text)
{
    if (!editor) {
        return;
    }
    if (text == QStringLiteral("Undo")) {
        QMetaObject::invokeMethod(editor, "undo");
    } else if (text == QStringLiteral("Redo")) {
        QMetaObject::invokeMethod(editor, "redo");
    } else if (text == QStringLiteral("Cut")) {
        QMetaObject::invokeMethod(editor, "cut");
    } else if (text == QStringLiteral("Copy")) {
        QMetaObject::invokeMethod(editor, "copy");
    } else if (text == QStringLiteral("Paste")) {
        QMetaObject::invokeMethod(editor, "paste");
    } else if (text == QStringLiteral("Delete")) {
        QMetaObject::invokeMethod(
            editor,
            "remove",
            Q_ARG(int, editor->property("selectionStart").toInt()),
            Q_ARG(int, editor->property("selectionEnd").toInt()));
    } else if (text == QStringLiteral("Select All")) {
        QMetaObject::invokeMethod(editor, "selectAll");
    }
}

void adjustTextMenu(QMenu *menu, QObject *editor)
{
    if (!editor) {
        return;
    }
    const bool readOnly = editor->property("readOnly").toBool();
    const bool interactiveSelection = editor->property("selectByMouse").toBool()
        || editor->property("selectByKeyboard").toBool();
    const bool hasSelection = !editor->property("selectedText").toString().isEmpty();
    const bool hasLength = editor->property("length").toInt() > 0;

    const auto actions = menu->actions();
    for (QAction *action : actions) {
        const QString text = action->text();
        if (text == QStringLiteral("Undo")) {
            action->setVisible(!readOnly);
            action->setEnabled(editor->property("canUndo").toBool());
        } else if (text == QStringLiteral("Redo")) {
            action->setVisible(!readOnly);
            action->setEnabled(editor->property("canRedo").toBool());
        } else if (text == QStringLiteral("Cut")) {
            action->setVisible(!readOnly);
            action->setEnabled(hasSelection);
        } else if (text == QStringLiteral("Copy")) {
            action->setVisible(interactiveSelection);
            action->setEnabled(hasSelection);
        } else if (text == QStringLiteral("Paste")) {
            action->setVisible(!readOnly);
            action->setEnabled(editor->property("canPaste").toBool());
        } else if (text == QStringLiteral("Delete")) {
            action->setVisible(!readOnly);
            action->setEnabled(hasSelection);
        } else if (text == QStringLiteral("Select All")) {
            action->setVisible(interactiveSelection);
            action->setEnabled(hasLength);
        }
    }
    for (int i = actions.size() - 2; i >= 0; --i) {
        if (actions[i]->isSeparator()) {
            actions[i]->setVisible(actions[i + 1]->isVisible());
        }
    }
}
}

void spectacle_qt_popup_menu(std::size_t ownerAddress,
                             std::size_t anchorAddress,
                             int kind,
                             const QStringList &texts,
                             const QList<int> &checked,
                             const QList<int> &enabled,
                             const QStringList &tooltips,
                             const QStringList &shortcuts)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    auto *anchorObject = reinterpret_cast<QObject *>(anchorAddress);
    if (!owner) {
        return;
    }
    auto *anchorItem = qobject_cast<QQuickItem *>(anchorObject);
    if (!anchorItem || !anchorItem->window()) {
        return;
    }
    g_lastAnchorWindow = anchorItem->window();

    QMenu *menu = findMenu(owner);
    if (!menu) {
        menu = new QMenu(nullptr);
        g_ownerMenus.insert(owner, menu);
        menu->setObjectName(QStringLiteral("spectacleQtMenu:")
                            + QString::fromLatin1(owner->metaObject()->className()));
        menu->setAttribute(Qt::WA_TranslucentBackground);
        menu->setToolTipsVisible(true);
        const QPointer<QObject> ownerPtr(owner);
        QObject::connect(menu, &QMenu::aboutToHide, menu, [ownerPtr]() {
            if (ownerPtr) {
                QMetaObject::invokeMethod(ownerPtr.data(), "menuClosed");
            }
        });
    }

    menu->clear();
    menu->setProperty("spectacleKind", kind);
    menu->setProperty("spectacleEditor", QVariant::fromValue<QObject *>(anchorObject));

    const QString sectionPrefix = QStringLiteral("\x01section:");
    const QString separatorText = QStringLiteral("\x01separator");
    const QString submenuPrefix = QStringLiteral("\x01submenu:");
    const QString subitemPrefix = QStringLiteral("\x01subitem:");
    const QString delayPrefix = QStringLiteral("\001delay:");
    const QString endSubmenuText = QStringLiteral("\001endsubmenu");
    const QPointer<QObject> ownerGuard(owner);
    QMenu *currentSubmenu = nullptr;
    for (int i = 0; i < texts.size(); ++i) {
        QString text = texts.at(i);
        if (text == endSubmenuText) {
            currentSubmenu = nullptr;
            continue;
        }
        if (text.startsWith(submenuPrefix)) {
            const QString spec = text.mid(submenuPrefix.size());
            QString iconName;
            QString title = spec;
            const int split = spec.indexOf(QLatin1Char('|'));
            if (split >= 0) {
                iconName = spec.left(split);
                title = spec.mid(split + 1);
            }
            currentSubmenu = menu->addMenu(title);
            QAction *submenuAction = currentSubmenu->menuAction();
            if (!iconName.isEmpty()) {
                submenuAction->setIcon(QIcon::fromTheme(iconName));
            }
            const bool enabledState = !(i < enabled.size() && enabled.at(i) == 0);
            currentSubmenu->setEnabled(enabledState);
            submenuAction->setEnabled(enabledState);
            continue;
        }
        if (text.startsWith(delayPrefix)) {
            auto *container = new QWidget(menu);
            auto *layout = new QHBoxLayout(container);
            layout->setContentsMargins(8, 2, 8, 2);
            auto *label = new QLabel(
                spectacle_qt_i18n_text(QStringLiteral("@label:spinbox"),
                                       QStringLiteral("Delay:")),
                container);
            auto *spin = new QDoubleSpinBox(container);
            spin->setObjectName(QStringLiteral("spectacleDelaySpinBox"));
            spin->setDecimals(1);
            spin->setRange(0.0, 999.0);
            spin->setSingleStep(1.0);
            spin->setSpecialValueText(spectacle_qt_i18n_text(
                QStringLiteral("@item 0 delay special value"), QStringLiteral("No Delay")));
            spin->setValue(text.mid(delayPrefix.size()).toDouble());
            label->setBuddy(spin);
            layout->addWidget(label);
            layout->addWidget(spin);
            layout->setAlignment(Qt::AlignLeft);
            auto *widgetAction = new QWidgetAction(menu);
            widgetAction->setObjectName(QStringLiteral("spectacleDelayAction"));
            widgetAction->setDefaultWidget(container);
            const bool enabledState = !(i < enabled.size() && enabled.at(i) == 0);
            widgetAction->setEnabled(enabledState);
            container->setEnabled(enabledState);
            widgetAction->setProperty("spectacleIndex", i);
            menu->addAction(widgetAction);
            QObject::connect(spin, qOverload<double>(&QDoubleSpinBox::valueChanged), menu,
                             [ownerGuard](double value) {
                                 if (ownerGuard) {
                                     QMetaObject::invokeMethod(ownerGuard.data(), "delayChanged",
                                                               Qt::DirectConnection,
                                                               Q_ARG(double, value));
                                 }
                             });
            continue;
        }
        if (text.startsWith(subitemPrefix)) {
            text = text.mid(subitemPrefix.size());
        }
        QMenu *target = currentSubmenu ? currentSubmenu : menu;
        if (text == separatorText) {
            target->addSeparator();
            continue;
        }
        if (text.startsWith(sectionPrefix)) {
            target->addSection(text.mid(sectionPrefix.size()));
            continue;
        }
        QAction *action = target->addAction(text);
        const int state = i < checked.size() ? checked.at(i) : -1;
        if (state >= 0) {
            action->setCheckable(true);
            action->setChecked(state == 1);
        }
        if (i < enabled.size() && enabled.at(i) == 0) {
            action->setEnabled(false);
        }
        if (i < tooltips.size() && !tooltips.at(i).isEmpty()) {
            action->setToolTip(tooltips.at(i));
        }
        if (i < shortcuts.size() && !shortcuts.at(i).isEmpty()) {
            action->setShortcuts(parseShortcutList(shortcuts.at(i)));
        }
        action->setProperty("spectacleIndex", i);
        const int actionIndex = i;
        QObject::connect(action, &QAction::triggered, menu,
                         [ownerGuard, kind, anchorObject, action, actionIndex]() {
                             if (!ownerGuard) {
                                 return;
                             }
                             if (kind == 1) {
                                 invokeEditorMethod(anchorObject, action->text());
                             }
                             QMetaObject::invokeMethod(ownerGuard.data(),
                                                       "menuActionTriggered",
                                                       Q_ARG(int, actionIndex),
                                                       Q_ARG(int, action->isChecked() ? 1 : 0));
                             if (action->isCheckable()) {
                                 const QPointer<QObject> anchorPtr(anchorObject);
                                 QTimer::singleShot(0, [ownerGuard, anchorPtr]() {
                                     if (ownerGuard && anchorPtr) {
                                         QMetaObject::invokeMethod(
                                             ownerGuard.data(),
                                             "popup",
                                             Q_ARG(QObject *, anchorPtr.data()));
                                     }
                                 });
                             }
                         });
    }

    if (kind == 1) {
        adjustTextMenu(menu, anchorObject);
        const auto actions = menu->actions();
        bool hasVisible = false;
        for (QAction *action : actions) {
            hasVisible = hasVisible || action->isVisible();
        }
        if (!hasVisible) {
            return;
        }
    }

    auto *menuWindow = anchorItem->window();
    const bool wayland =
        QGuiApplication::platformName().contains(QStringLiteral("wayland"))
        || qEnvironmentVariableIntValue("SPECTACLE_MENU_FORCE_WAYLAND") != 0;
    QPoint point;
    if (wayland) {
        const QRect anchorRect =
            QRectF{anchorItem->mapToScene(QPointF(0, 0)), anchorItem->size()}.toRect();
        Qt::Edges anchor = Qt::BottomEdge | Qt::LeftEdge;
        Qt::Edges gravity = Qt::BottomEdge | Qt::RightEdge;
        if (QGuiApplication::layoutDirection() == Qt::RightToLeft) {
            anchor = Qt::BottomEdge | Qt::RightEdge;
        }
        menu->winId();
        if (QWindow *handle = menu->windowHandle()) {
            handle->setTransientParent(menuWindow);
            handle->setProperty("_q_waylandPopupAnchorRect", anchorRect);
            handle->setProperty("_q_waylandPopupAnchor", int(anchor));
            handle->setProperty("_q_waylandPopupGravity", int(gravity));
            // slide_x | flip_y
            handle->setProperty("_q_waylandPopupConstraintAdjustment", 1u | 8u);
        }
    } else {
        menu->winId();
        if (QWindow *handle = menu->windowHandle()) {
            handle->setTransientParent(menuWindow);
        }
        point = anchorItem->mapToGlobal(QPointF(0, anchorItem->height())).toPoint();
        if (menuWindow->screen()) {
            const QRect screenRect = menuWindow->screen()->geometry();
            const QSize sizeHint = menu->sizeHint();
            if (point.y() + sizeHint.height() > screenRect.bottom()) {
                point.setY(point.y() - anchorItem->height() - sizeHint.height());
            }
            if (point.x() + sizeHint.width() > screenRect.right()) {
                point.setX(point.x() - sizeHint.width() + anchorItem->width());
            }
        }
    }

    // Workaround do SpectacleMenu::popup: soltar o grab do mouse antes de abrir.
    const QPointer<QQuickWindow> windowPtr(menuWindow);
    QTimer::singleShot(0, menu, [menu, point, windowPtr]() {
        if (windowPtr && windowPtr->mouseGrabberItem()) {
            windowPtr->mouseGrabberItem()->ungrabMouse();
        }
        menu->popup(point);
    });
}

namespace {
QApplication *g_application = nullptr;
}

std::size_t spectacle_qt_create_application()
{
    if (!g_application) {
        static char programName[] = "spectacle-qt-probe";
        static char *argv[] = {programName, nullptr};
        static int argc = 1;
        g_application = new QApplication(argc, argv);
        QGuiApplication::setApplicationDisplayName(QStringLiteral("Spectacle"));
        QGuiApplication::setApplicationName(QStringLiteral("spectacle"));
        QGuiApplication::setDesktopFileName(QStringLiteral("org.kde.spectacle"));
        spectacle_qt_ensure_icon_theme();
        spectacle_qt_configure_logging();
        spectacle_qt_install_session_management();
    }
    return reinterpret_cast<std::size_t>(g_application);
}

int spectacle_qt_application_exec(std::size_t app)
{
    auto *application = reinterpret_cast<QApplication *>(app);
    return application ? application->exec() : 1;
}

QWindow *spectacle_qt_menu_anchor_window()
{
    return g_lastAnchorWindow.data();
}

void spectacle_qt_hide_menu(std::size_t ownerAddress)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (QMenu *menu = findMenu(owner)) {
        menu->hide();
    }
}
