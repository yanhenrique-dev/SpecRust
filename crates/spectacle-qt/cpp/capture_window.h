#pragma once

#include <QByteArray>
#include <QList>
#include <QObject>
#include <QPalette>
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
class QKeyEvent;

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
    Q_INVOKABLE QString xi18np(const QString &singular, const QString &plural, int n) const
    {
        return n == 1 ? singular : plural;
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

// Shell F3 de CaptureWindow/SpectacleWindow/ViewerWindow (QQuickView):
// sobreposição multi-tela, diálogo e viewer com o subset F3 das janelas C++.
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
    enum Mode {
        NoMode,
        Overlay,
        Dialog,
        Viewer,
    };

    enum TitlePreset {
        Default,
        Timer,
        Unsaved,
        Saved,
        Modified,
        Previous,
    };

    explicit CaptureWindow(QWindow *parent = nullptr);
    explicit CaptureWindow(QScreen *screen, QWindow *parent = nullptr);
    ~CaptureWindow() override;

    bool loadOverlay();
    bool loadPage(const QString &qmlFile, bool captureEvents, bool annotating, bool resetCapture = true);
    bool loadDialog();
    bool loadViewer();
    bool loadViewerExisting();
    QQuickItem *overlayRoot() const;
    QObject *selectionEditorObject() const { return m_editor; }

    Mode mode() const { return m_mode; }
    bool isAnnotating() const;
    void setAnnotating(bool annotating);
    qreal logicalX() const;
    qreal logicalY() const;
    QScreen *screenToFollow() const;
    qreal maxDevicePixelRatio() const;
    QVariantList captureWindows() const;

    static QList<CaptureWindow *> instances();
    static void setVisibilityForAll(QWindow::Visibility visibility);
    static void setTitleForAll(TitlePreset preset, const QString &fileName = QString());
    static void closeAll();
    // OVL-01: telas cuja geometria lógica intersecta a imagem (ou todas em
    // modo vídeo / imagem vazia).
    static QRectF logicalScreenGeometry(const QScreen *screen);
    static QList<int> screenIndexesForCapture(const QList<QRectF> &logicalScreens,
                                              const QRectF &imageLogicalRect,
                                              bool videoMode);
    // OVL-28: prepara todas as CaptureWindows overlay para a gravação de
    // região (hidden -> transparent input/stays on top/LayerShell overlay ->
    // fullscreen) e retorna quantas foram configuradas.
    static int prepareRecordingOverlays();
    static QString lastXdgToplevelTag();

    // CAP-30: durante o atraso da captura, esconde/minimiza as janelas do
    // Spectacle sem animação, oculta aos <=500 ms e restaura no cancelamento.
    static int beginCaptureDelay();
    static void hideCaptureDelayWindows();
    static void restoreCaptureDelayWindows();
    static bool hasVisibleViewerWindow();

    // OVL-28: configura esta janela como overlay de gravação (input
    // transparente, always-on-top, LayerShell overlay em todas as âncoras,
    // exclusiveZone -1, keyboard none, closeOnDismissed).
    void prepareRecordingOverlay();
    bool isRecordingOverlay() const { return m_recordingOverlay; }
    bool recordingOverlayCloseOnDismissed() const { return m_recordingOverlayCloseOnDismissed; }
    int recordingOverlayLayer() const { return m_recordingOverlayLayer; }
    int recordingOverlayAnchors() const { return m_recordingOverlayAnchors; }
    int recordingOverlayExclusiveZone() const { return m_recordingOverlayExclusiveZone; }
    int recordingOverlayKeyboardInteractivity() const { return m_recordingOverlayKeyboardInteractivity; }
    // SYS-17: XDG_ACTIVATION_TOKEN reaplicado ao mostrar e limpo após uso.
    static void setActivationToken(const QByteArray &token);
    static bool hasActivationToken();
    static QByteArray lastAppliedActivationToken();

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

    // Remove a janela de captura associada a uma tela removida (sem crash).
    void handleScreenRemoved(QScreen *screen);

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
    void showFontDialog();
    void showColorDialog(int option);
    void showPrintDialog();

public:
    // Define o título da janela a partir de um preset (ex.: viewer "Unsaved*" ou
    // nome do arquivo em `-E`). Diferente de setTitleForAll, vale também para
    // janelas Viewer/Diálogo fora de s_captureWindows.
    void applyTitlePreset(TitlePreset preset, const QString &fileName = QString());

Q_SIGNALS:
    void annotatingChanged();
    void logicalXChanged();
    void logicalYChanged();
    void screenToFollowChanged();
    void maxDevicePixelRatioChanged();
    void allExposed();

protected:
    bool event(QEvent *event) override;
    bool eventFilter(QObject *watched, QEvent *event) override;
    void exposeEvent(QExposeEvent *event) override;
    void showEvent(QShowEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;
    void keyPressEvent(QKeyEvent *event) override;
    void keyReleaseEvent(QKeyEvent *event) override;

private Q_SLOTS:
    void syncGeometryWithScreen();
    void updateMinimumSize();
    void updateColor();

private:
    void setBackgroundColorRole(QPalette::ColorRole role);
    void createPrelude();
    void configureScreenForEditor();
    void maybeAllExposed();
    void resetEditorFromWindows();
    void registerCaptureWindow();
    void unregisterCaptureWindow();
    QString ensureFakeImage();
    QPointF mapSceneToLogicalGlobalPoint(const QPointF &scenePoint) const;
    QRectF mapFromPlatformRect(const QRectF &rect, qreal dpr) const;
    void updateItemCursor(QQuickItem *item);
    QSize viewerScreenSize() const;
    static QString titlePresetString(TitlePreset preset, const QString &fileName = QString());

    QQmlEngine *m_engine = nullptr;
    QQmlContext *m_context = nullptr;
    QPointer<QObject> m_prelude;
    QPointer<QScreen> m_screenToFollow;
    std::unique_ptr<QQmlComponent> m_component;
    QObject *m_editor = nullptr;
    bool m_editorConnected = false;
    bool m_annotating = true;
    bool m_registered = false;
    Mode m_mode = NoMode;
    QPalette::ColorRole m_backgroundColorRole = QPalette::Window;
    int m_acceptedCount = 0;
    QRectF m_lastAcceptedRect;
    int m_lastAcceptedActions = 0;
    int m_pressedKeys = 0;
    bool m_recordingOverlay = false;
    bool m_recordingOverlayCloseOnDismissed = false;
    int m_recordingOverlayLayer = 0;
    int m_recordingOverlayAnchors = 0;
    int m_recordingOverlayExclusiveZone = 0;
    int m_recordingOverlayKeyboardInteractivity = 0;

    static QList<CaptureWindow *> s_captureWindows;
    static QList<CaptureWindow *> s_windows;
    static qreal s_maxDevicePixelRatio;
    static bool s_synchronizingVisibility;
    static bool s_synchronizingTitle;
    static bool s_resetPending;
    static QByteArray s_activationToken;
    static QByteArray s_lastAppliedActivationToken;
    static TitlePreset s_lastTitlePreset;
    static QString s_previousTitle;
    static QString s_lastXdgToplevelTag;
};
