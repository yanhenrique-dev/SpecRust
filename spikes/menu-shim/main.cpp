#include <QApplication>
#include <QMenu>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickView>
#include <QTimer>
#include <QUrl>
#include <QDebug>

// Spike F0: prova que um QMenu de Qt Widgets pode ser aberto e ancorado a um
// botão QML dentro de um QApplication híbrido (o padrão do Spectacle real).
class MenuHost : public QObject {
    Q_OBJECT
public slots:
    void popup(QQuickItem *item) {
        auto *menu = new QMenu();
        menu->addAction(QStringLiteral("Salvar"), this, [menu]() {
            qWarning().noquote() << "MENU_ACTION triggered=Salvar";
            menu->close();
        });
        menu->addAction(QStringLiteral("Copiar"), this, [menu]() {
            qWarning().noquote() << "MENU_ACTION triggered=Copiar";
            menu->close();
        });
        menu->addSeparator();
        menu->addAction(QStringLiteral("Preferências…"));
        const QPoint globalPos = item->mapToGlobal(QPointF(0, item->height())).toPoint();
        menu->popup(globalPos);
        qWarning().noquote() << "MENU_POPUP anchor=" << globalPos.x() << globalPos.y()
                          << "visible=" << menu->isVisible()
                          << "actions=" << menu->actions().size();
        QTimer::singleShot(150, this, [menu]() {
            qWarning().noquote() << "MENU_AFTER_150 visible=" << menu->isVisible();
            if (!menu->actions().isEmpty()) {
                menu->actions().constFirst()->trigger();
            }
        });
    }
};

int main(int argc, char **argv) {
    QApplication app(argc, argv);
    if (argc < 2) {
        qCritical() << "uso: menu-shim <arquivo.qml>";
        return 2;
    }
    QQuickView view;
    MenuHost host;
    view.rootContext()->setContextProperty(QStringLiteral("menuHost"), &host);
    view.setResizeMode(QQuickView::SizeRootObjectToView);
    view.resize(360, 220);
    view.setSource(QUrl::fromLocalFile(QString::fromLocal8Bit(argv[1])));
    qWarning().noquote() << "QML_STATUS" << int(view.status()) << "errors=" << view.errors().size();
    if (view.status() != QQuickView::Ready) {
        qCritical() << "QML não carregou";
        return 3;
    }
    view.show();
    qWarning().noquote() << "QML_SHOWN root=" << (view.rootObject() != nullptr);
    QTimer::singleShot(600, &app, &QCoreApplication::quit);
    return app.exec();
}

#include "main.moc"
