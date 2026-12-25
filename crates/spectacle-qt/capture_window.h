#pragma once

#include <QList>
#include <QObject>
#include <QPointF>
#include <QPointer>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickView>
#include <QRectF>
#include <QScreen>
#include <QString>
#include <QUrl>
#include <QVariant>
#include <QVariantList>

#include <memory>

class QQmlComponent;

// Fallback de tradução quando o KF6I18nQml não está disponível no build:
// devolve o texto fonte (com %1..%n substituídos). Com KF6, o CaptureWindow
// usa KLocalizedQmlContext (domínio "spectacle") como no SpectacleCore.cpp.
class I18nContext : public QObject
{
    Q_OBJECT
public:
    explicit I18nContext(QObject *parent = nullptr)
        : QObject(parent)
    {
    }

    Q_INVOKABLE QString i18n(const QString &text) const { return text; }
    Q_INVOKABLE QString i18n(const QString &text, const QVariant &a1) const
    {
        return format(text, {a1});
    }
    Q_INVOKABLE QString i18n(const QString &text, const QVariant &a1, const QVariant &a2) const
    {
        return format(text, {a1, a2});
    }
    Q_INVOKABLE QString i18nc(const QString &context, const QString &text) const
    {
        Q_UNUSED(context);
        return text;
    }
    Q_INVOKABLE QString i18nc(const QString &context, const QString &text, const QVariant &a1) const
    {
        Q_UNUSED(context);
        return format(text, {a1});
    }
    Q_INVOKABLE QString i18nc(const QString &context, const QString &text, const QVariant &a1, const QVariant &a2) const
    {
        Q_UNUSED(context);
        return format(text, {a1, a2});
    }
    Q_INVOKABLE QString xi18n(const QString &text) const { return text; }
    Q_INVOKABLE QString xi18nc(const QString &context, const QString &text) const
    {
        Q_UNUSED(context);
        return text;
    }
    Q_INVOKABLE QString i18np(const QString &singular, const QString &plural, int n) const
    {
        return n == 1 ? singular : plural;
    }
    Q_INVOKABLE QString i18ncp(const QString &context, const QString &singular, const QString &plural, int n) const
    {
        Q_UNUSED(context);
        return n == 1 ? singular : plural;
    }

private:
    static QString format(const QString &text, std::initializer_list<QVariant> args)
    {
        QString out = text;
        int index = 1;
        for (const QVariant &arg : args) {
            out.replace(QStringLiteral("%") + QString::number(index), arg.toString());
            ++index;
        }
        return out;
    }
};

// CaptureWindow mínimo da F3 (porta de SpectacleWindow + CaptureWindow):
// QQuickView com contexto `contextWindow` apontando para si, prelude que cria
// AnnotationDocument, geometria da tela, e eventFilter que encaminha eventos
// do item raiz ao singleton Rust SelectionEditor.
class CaptureWindow : public QQuickView
{
    Q_OBJECT
    Q_PROPERTY(bool annotating READ isAnnotating WRITE setAnnotating NOTIFY annotatingChanged FINAL)
    Q_PROPERTY(qreal logicalX READ logicalX NOTIFY logicalXChanged)
    Q_PROPERTY(qreal logicalY READ logicalY NOTIFY logicalYChanged)
    Q_PROPERTY(QScreen *screenToFollow READ screenToFollow NOTIFY screenToFollowChanged)
    Q_PROPERTY(qreal maxDevicePixelRatio READ maxDevicePixelRatio NOTIFY maxDevicePixelRatioChanged)
    Q_PROPERTY(QVariantList captureWindows READ captureWindows CONSTANT)

public:
    explicit CaptureWindow(QWindow *parent = nullptr);
    ~CaptureWindow() override;

    bool loadOverlay();
    bool loadPage(const QString &qmlFile, bool captureEvents, bool annotating);
    bool loadDialog();
    bool loadViewer();
    QQuickItem *overlayRoot() const;
    QObject *selectionEditorObject() const { return m_editor; }

    bool isAnnotating() const;
    void setAnnotating(bool annotating);
    qreal logicalX() const;
    qreal logicalY() const;
    QScreen *screenToFollow() const;
    qreal maxDevicePixelRatio() const;
    QVariantList captureWindows() const;

    int acceptedCount() const { return m_acceptedCount; }
    QRectF lastAcceptedRect() const { return m_lastAcceptedRect; }
    int lastAcceptedActions() const { return m_lastAcceptedActions; }

    Q_INVOKABLE qreal dprRound(qreal value) const;
    Q_INVOKABLE QPointF dprRound(const QPointF &point) const;
    Q_INVOKABLE qreal dprCeil(qreal value) const;
    Q_INVOKABLE qreal dprFloor(qreal value) const;
    Q_INVOKABLE QString baseFileName(const QUrl &url) const;
    Q_INVOKABLE void startDrag();
    Q_INVOKABLE bool startSystemMove();

    // Helpers de teste (enviam eventos sintéticos ao item raiz).
    void sendMousePress(const QPointF &pos, Qt::MouseButton button = Qt::LeftButton, bool synthesized = false);
    void sendMouseMove(const QPointF &pos, Qt::MouseButtons buttons = Qt::NoButton);
    void sendMouseRelease(const QPointF &pos, Qt::MouseButton button = Qt::LeftButton);
    void sendMouseDoubleClick(const QPointF &pos, Qt::MouseButton button = Qt::LeftButton);
    void sendHoverMove(const QPointF &pos);
    void sendKeyPress(int key, Qt::KeyboardModifiers modifiers = Qt::NoModifier);
    void sendKeyRelease(int key, Qt::KeyboardModifiers modifiers = Qt::NoModifier);

public Q_SLOTS:
    bool accept();
    void cancel();
    void save();
    void saveAs();
    void copyImage();
    void copyLocation();
    void showPreferencesDialog();
    void showColorDialog(int option);
    void showPrintDialog();

Q_SIGNALS:
    void annotatingChanged();
    void logicalXChanged();
    void logicalYChanged();
    void screenToFollowChanged();
    void maxDevicePixelRatioChanged();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void createPrelude();
    void configureScreenForEditor();
    QString ensureFakeImage();
    QPointF mapSceneToLogicalGlobalPoint(const QPointF &scenePoint) const;
    QRectF mapFromPlatformRect(const QRectF &rect, qreal dpr) const;
    void updateItemCursor(QQuickItem *item);

    QQmlEngine *m_engine = nullptr;
    QQmlContext *m_context = nullptr;
    QPointer<QObject> m_prelude;
    QPointer<QScreen> m_screenToFollow;
    std::unique_ptr<QQmlComponent> m_component;
    QObject *m_editor = nullptr;
    bool m_editorConnected = false;
    bool m_annotating = true;
    int m_acceptedCount = 0;
    QRectF m_lastAcceptedRect;
    int m_lastAcceptedActions = 0;
};
