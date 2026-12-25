#include "menu_shim.h"

#include <QAction>
#include <QApplication>
#include <QMenu>
#include <QMetaObject>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QTimer>

namespace {
QMenu *findMenu(QObject *owner)
{
    return owner ? owner->findChild<QMenu *>(QStringLiteral("spectacleQtMenu")) : nullptr;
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
                             const QList<int> &enabled)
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

    QMenu *menu = findMenu(owner);
    if (!menu) {
        menu = new QMenu(nullptr);
        menu->setObjectName(QStringLiteral("spectacleQtMenu:")
                            + QString::fromLatin1(owner->metaObject()->className()));
        menu->setAttribute(Qt::WA_TranslucentBackground);
        menu->setToolTipsVisible(true);
        const QPointer<QObject> ownerPtr(owner);
        QObject::connect(menu, &QMenu::triggered, menu, [ownerPtr](QAction *action) {
            if (!ownerPtr) {
                return;
            }
            auto *menuObj = qobject_cast<QMenu *>(action->parent());
            const int index = menuObj ? menuObj->actions().indexOf(action) : -1;
            if (menuObj && menuObj->property("spectacleKind").toInt() == 1) {
                invokeEditorMethod(menuObj->property("spectacleEditor").value<QObject *>(),
                                   action->text());
            }
            QMetaObject::invokeMethod(ownerPtr.data(),
                                      "menuActionTriggered",
                                      Q_ARG(int, index),
                                      Q_ARG(int, action->isChecked() ? 1 : 0));
        });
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
    for (int i = 0; i < texts.size(); ++i) {
        const QString text = texts.at(i);
        if (text == separatorText) {
            menu->addSeparator();
            continue;
        }
        if (text.startsWith(sectionPrefix)) {
            menu->addSection(text.mid(sectionPrefix.size()));
            continue;
        }
        QAction *action = menu->addAction(text);
        const int state = i < checked.size() ? checked.at(i) : -1;
        if (state >= 0) {
            action->setCheckable(true);
            action->setChecked(state == 1);
        }
        if (i < enabled.size() && enabled.at(i) == 0) {
            action->setEnabled(false);
        }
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
    const QPoint pointF = anchorItem->mapToGlobal(QPointF(0, anchorItem->height())).toPoint();
    QPoint point = pointF;
    if (menuWindow->screen()) {
        const QRect screenRect = menuWindow->screen()->geometry();
        const QSize sizeHint = menu->sizeHint();
        if (point.y() + sizeHint.height() > screenRect.bottom()) {
            point.setY(point.y() - anchorItem->height() - sizeHint.height());
        }
        if (point.x() + sizeHint.width() > screenRect.right()) {
            point.setX(point.x() - anchorItem->width() + sizeHint.width());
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
    }
    return reinterpret_cast<std::size_t>(g_application);
}

int spectacle_qt_application_exec(std::size_t app)
{
    auto *application = reinterpret_cast<QApplication *>(app);
    return application ? application->exec() : 1;
}

void spectacle_qt_hide_menu(std::size_t ownerAddress)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (QMenu *menu = findMenu(owner)) {
        menu->hide();
    }
}
