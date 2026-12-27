#include "annotation_shim.h"

#include <QColorDialog>
#include <QFontDialog>
#include <QImage>
#include <QMetaEnum>
#include <QMetaObject>
#include <QObject>
#include <QPointF>
#include <QPointer>
#include <QQmlEngine>
#include <QRectF>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QWindow>
#include <memory>

#ifdef SPECTACLE_QT_KF6_CONFIG
#include <KConfig>
#include <KConfigGroup>
#include <KSharedConfig>
#endif

#include "core_factory.h"

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
#include <kquickimageeditor/annotationdocument.h>
#include <kquickimageeditor/annotationtool.h>
#endif

namespace {
QPointer<QObject> g_document;
std::unique_ptr<QTimer> g_syncTimer;
QMetaObject::Connection g_repaintConnection;
QMetaObject::Connection g_timerConnection;
int g_syncCount = 0;
int g_repaintCount = 0;
#ifdef SPECTACLE_QT_KF6_CONFIG
bool g_annotationConfigInitialized = false;
QString g_annotationConfigPath;
#endif

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
AnnotationDocument *annotationDocument()
{
    return qobject_cast<AnnotationDocument *>(g_document.data());
}
#endif

#ifdef SPECTACLE_QT_KF6_CONFIG
QObject *annotationConfigObject()
{
    QQmlEngine *engine = g_document ? qmlEngine(g_document.data()) : nullptr;
    if (!engine) {
        return nullptr;
    }
    return engine->singletonInstance<QObject *>(QStringLiteral("org.kde.kquickimageeditor"),
                                                QStringLiteral("AnnotationConfig"));
}
#endif

bool renderDocumentToExport()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    QImage image = document->renderToImage();
    if (image.isNull()) {
        return false;
    }
    const QPointF canvasPos = document->canvasRect().topLeft();
    image.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    image.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    ++g_syncCount;
    spectacle_qt_export_manager_set_image(QVariant::fromValue(image));
    return true;
#else
    return false;
#endif
}

void ensureTimer()
{
    if (g_syncTimer) {
        return;
    }
    g_syncTimer = std::make_unique<QTimer>();
    g_syncTimer->setSingleShot(true);
    g_syncTimer->setInterval(400);
    g_timerConnection = QObject::connect(g_syncTimer.get(), &QTimer::timeout, []() {
        renderDocumentToExport();
    });
}
}

bool spectacle_qt_annotation_available()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    return true;
#else
    return false;
#endif
}

namespace {
void setDialogTransientParent(QWidget *dialog, QWindow *transientParent)
{
    if (!dialog || !transientParent) {
        return;
    }
    dialog->winId();
    if (QWindow *dialogWindow = dialog->windowHandle()) {
        dialogWindow->setTransientParent(transientParent);
    }
}
}

bool spectacle_qt_annotation_show_font_dialog(QWindow *transientParent,
                                              const QVariant &documentVariant)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = qobject_cast<AnnotationDocument *>(documentVariant.value<QObject *>());
    if (!document || !document->tool() || !document->selectedItemWrapper()) {
        return false;
    }
    auto *tool = document->tool();
    auto *wrapper = document->selectedItemWrapper();
    QFont font;
    if (tool->type() == AnnotationTool::SelectTool
        || (tool->type() == AnnotationTool::TextTool
            && wrapper->options().testFlag(AnnotationTool::TextOption))) {
        font = wrapper->font();
    } else {
        font = tool->font();
    }

    auto *dialog = new QFontDialog(font);
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    setDialogTransientParent(dialog, transientParent);
    if (transientParent && transientParent->flags().testFlag(Qt::WindowStaysOnTopHint)) {
        dialog->setWindowFlag(Qt::WindowStaysOnTopHint, true);
    }

    QPointer<AnnotationDocument> documentGuard(document);
    QObject::connect(dialog, &QFontDialog::fontSelected, dialog,
                     [documentGuard](const QFont &font) {
                         auto *document = documentGuard.data();
                         if (!document || !document->tool() || !document->selectedItemWrapper()) {
                             return;
                         }
                         QFont newFont = font;
                         // Copiado de stripRegularStyleName() em
                         // KFontChooserDialog (bug KDE 378523).
                         if (newFont.weight() == QFont::Normal
                             && (newFont.styleName() == QStringLiteral("Regular")
                                 || newFont.styleName() == QStringLiteral("Normal")
                                 || newFont.styleName() == QStringLiteral("Book")
                                 || newFont.styleName() == QStringLiteral("Roman"))) {
                             newFont.setStyleName(QString());
                         }
                         auto *tool = document->tool();
                         auto *wrapper = document->selectedItemWrapper();
                         if (tool->type() == AnnotationTool::SelectTool) {
                             wrapper->setFont(newFont);
                             wrapper->commitChanges();
                         } else if (tool->type() == AnnotationTool::TextTool
                                    && wrapper->options().testFlag(AnnotationTool::TextOption)) {
                             tool->setFont(newFont);
                             wrapper->setFont(newFont);
                             wrapper->commitChanges();
                         } else {
                             tool->setFont(newFont);
                         }
                     });
    dialog->open();
    return true;
#else
    Q_UNUSED(transientParent);
    Q_UNUSED(documentVariant);
    return false;
#endif
}

bool spectacle_qt_annotation_show_color_dialog(QWindow *transientParent,
                                               const QVariant &documentVariant,
                                               int option)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    if (option != AnnotationTool::StrokeOption && option != AnnotationTool::FillOption
        && option != AnnotationTool::FontOption) {
        qWarning("invalid option argument for annotation color dialog: %d", option);
        return false;
    }
    auto *document = qobject_cast<AnnotationDocument *>(documentVariant.value<QObject *>());
    if (!document || !document->tool() || !document->selectedItemWrapper()) {
        return false;
    }
    auto *tool = document->tool();
    auto *wrapper = document->selectedItemWrapper();
    const bool useSelection = tool->type() == AnnotationTool::SelectTool
        || (tool->type() == AnnotationTool::TextTool
            && wrapper->options().testFlag(AnnotationTool::TextOption));

    const auto readColor = [&](const AnnotationTool *targetTool,
                               const SelectedItemWrapper *targetWrapper) -> QColor {
        switch (option) {
        case AnnotationTool::StrokeOption:
            return useSelection ? targetWrapper->strokeColor() : targetTool->strokeColor();
        case AnnotationTool::FillOption:
            return useSelection ? targetWrapper->fillColor() : targetTool->fillColor();
        case AnnotationTool::FontOption:
            return useSelection ? targetWrapper->fontColor() : targetTool->fontColor();
        default:
            return {};
        }
    };

    const QColor color = readColor(tool, wrapper);
    // O construtor QColorDialog(const QColor&) descarta o alpha inicial; usar
    // o construtor padrão + ShowAlphaChannel + setCurrentColor preserva-o.
    auto *dialog = new QColorDialog();
    dialog->setOption(QColorDialog::ShowAlphaChannel);
    dialog->setCurrentColor(color);
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    setDialogTransientParent(dialog, transientParent);
    if (transientParent && transientParent->flags().testFlag(Qt::WindowStaysOnTopHint)) {
        dialog->setWindowFlag(Qt::WindowStaysOnTopHint, true);
    }

    QPointer<AnnotationDocument> documentGuard(document);
    QObject::connect(dialog, &QColorDialog::colorSelected, dialog,
                     [documentGuard, option](const QColor &color) {
                         auto *document = documentGuard.data();
                         if (!document || !document->tool() || !document->selectedItemWrapper()) {
                             return;
                         }
                         auto *tool = document->tool();
                         auto *wrapper = document->selectedItemWrapper();
                         const auto applyTool = [&](const QColor &value) {
                             switch (option) {
                             case AnnotationTool::StrokeOption:
                                 tool->setStrokeColor(value);
                                 break;
                             case AnnotationTool::FillOption:
                                 tool->setFillColor(value);
                                 break;
                             case AnnotationTool::FontOption:
                                 tool->setFontColor(value);
                                 break;
                             default:
                                 break;
                             }
                         };
                         const auto applyWrapper = [&](const QColor &value) {
                             switch (option) {
                             case AnnotationTool::StrokeOption:
                                 wrapper->setStrokeColor(value);
                                 break;
                             case AnnotationTool::FillOption:
                                 wrapper->setFillColor(value);
                                 break;
                             case AnnotationTool::FontOption:
                                 wrapper->setFontColor(value);
                                 break;
                             default:
                                 break;
                             }
                         };
                         if (tool->type() == AnnotationTool::SelectTool) {
                             applyWrapper(color);
                             wrapper->commitChanges();
                         } else if (tool->type() == AnnotationTool::TextTool
                                    && wrapper->options().testFlag(AnnotationTool::TextOption)) {
                             applyTool(color);
                             applyWrapper(color);
                             wrapper->commitChanges();
                         } else {
                             applyTool(color);
                         }
                     });
    dialog->open();
    return true;
#else
    Q_UNUSED(transientParent);
    Q_UNUSED(documentVariant);
    Q_UNUSED(option);
    return false;
#endif
}

bool spectacle_qt_annotation_attach(const QVariant &documentVariant)
{
    if (g_repaintConnection) {
        QObject::disconnect(g_repaintConnection);
        g_repaintConnection = {};
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    g_document = documentVariant.value<QObject *>();
    if (!g_document) {
        return false;
    }
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    ensureTimer();
    g_repaintConnection = QObject::connect(
        document,
        &AnnotationDocument::repaintNeeded,
        g_syncTimer.get(),
        [](AnnotationDocument::RepaintTypes) {
            ++g_repaintCount;
            if (g_syncTimer) {
                g_syncTimer->start();
            }
        });
    return true;
#else
    return false;
#endif
}

bool spectacle_qt_annotation_attached()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    return annotationDocument() != nullptr;
#else
    return false;
#endif
}

QVariant spectacle_qt_annotation_document_variant()
{
    return QVariant::fromValue<QObject *>(g_document.data());
}

void spectacle_qt_annotation_init_config(const QString &path)
{
#ifdef SPECTACLE_QT_KF6_CONFIG
    if (path.isEmpty()) {
        return;
    }
    if (g_annotationConfigInitialized && g_annotationConfigPath == path) {
        return;
    }
    // O AnnotationConfig do KQuickImageEditor abre KSharedConfig::openConfig()
    // sem caminho; setMainConfigName aponta esse KConfig para o mesmo
    // spectaclerc usado pelo SettingsStore (SPECTACLE_CONFIG nos probes).
    KConfig::setMainConfigName(path);
    g_annotationConfigPath = path;
    g_annotationConfigInitialized = true;
#else
    Q_UNUSED(path);
#endif
}

bool spectacle_qt_annotation_config_available()
{
#ifdef SPECTACLE_QT_KF6_CONFIG
    return annotationConfigObject() != nullptr;
#else
    return false;
#endif
}

bool spectacle_qt_annotation_save_config()
{
#ifdef SPECTACLE_QT_KF6_CONFIG
    QObject *config = annotationConfigObject();
    if (!config) {
        return false;
    }
    auto shared = KSharedConfig::openConfig();
    if (shared) {
        // Relê o disco antes de gravar para preservar grupos alterados pelo
        // SettingsStore (ex.: [General]) desde a abertura do KConfig.
        shared->reparseConfiguration();
    }
    bool saved = false;
    const bool invoked = QMetaObject::invokeMethod(config,
                                                   "save",
                                                   Qt::DirectConnection,
                                                   Q_RETURN_ARG(bool, saved));
    if (shared) {
        shared->syncNow();
    }
    return invoked && saved;
#else
    return false;
#endif
}

bool spectacle_qt_annotation_reload_config()
{
#ifdef SPECTACLE_QT_KF6_CONFIG
    auto shared = KSharedConfig::openConfig();
    if (!shared) {
        return false;
    }
    shared->reparseConfiguration();
    return true;
#else
    return false;
#endif
}

QString spectacle_qt_annotation_config_value(const QString &key)
{
#ifdef SPECTACLE_QT_KF6_CONFIG
    auto shared = KSharedConfig::openConfig();
    if (!shared) {
        return QString();
    }
    return shared->group(QStringLiteral("Annotations")).readEntry(key, QString());
#else
    Q_UNUSED(key);
    return QString();
#endif
}

bool spectacle_qt_annotation_timer_active()
{
    return g_syncTimer && g_syncTimer->isActive();
}

int spectacle_qt_annotation_sync_count()
{
    return g_syncCount;
}

int spectacle_qt_annotation_repaint_count()
{
    return g_repaintCount;
}

bool spectacle_qt_annotation_sync_now()
{
    if (!g_syncTimer || !g_syncTimer->isActive()) {
        return false;
    }
    g_syncTimer->stop();
    return renderDocumentToExport();
}

bool spectacle_qt_annotation_render_to_export()
{
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    return renderDocumentToExport();
}

QVariant spectacle_qt_annotation_render_image()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return QVariant();
    }
    QImage image = document->renderToImage();
    if (image.isNull()) {
        return QVariant();
    }
    const QPointF canvasPos = document->canvasRect().topLeft();
    image.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    image.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    return QVariant::fromValue(image);
#else
    return QVariant();
#endif
}

bool spectacle_qt_annotation_new_capture_from_file(const QString &path)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    document->clearAnnotations();
    document->setBaseImage(path);
    // clearAnnotations/setBaseImage emitem repaintNeeded e reiniciam o timer;
    // setExportImage (upstream) para o timer ao final.
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    const QImage baseImage = document->baseImage();
    if (baseImage.isNull()) {
        return false;
    }
    QImage image = baseImage;
    const QPointF canvasPos = document->canvasRect().topLeft();
    image.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    image.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    ++g_syncCount;
    spectacle_qt_export_manager_set_image(QVariant::fromValue(image));
    return true;
#else
    Q_UNUSED(path);
    return false;
#endif
}

bool spectacle_qt_annotation_new_capture_from_image(const QVariant &imageVariant)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    const QImage image = imageVariant.value<QImage>();
    if (image.isNull()) {
        return false;
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    document->clearAnnotations();
    document->setBaseImage(image);
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    const QImage baseImage = document->baseImage();
    const QPointF canvasPos = document->canvasRect().topLeft();
    QImage exported = baseImage;
    exported.setText(QStringLiteral("logicalX"), QString::number(canvasPos.x()));
    exported.setText(QStringLiteral("logicalY"), QString::number(canvasPos.y()));
    ++g_syncCount;
    spectacle_qt_export_manager_set_image(QVariant::fromValue(exported));
    return true;
#else
    Q_UNUSED(imageVariant);
    return false;
#endif
}

bool spectacle_qt_annotation_crop_canvas(double x, double y, double width, double height)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    document->cropCanvas(QRectF(x, y, width, height));
    if (g_syncTimer && g_syncTimer->isActive()) {
        g_syncTimer->stop();
    }
    return renderDocumentToExport();
#else
    Q_UNUSED(x);
    Q_UNUSED(y);
    Q_UNUSED(width);
    Q_UNUSED(height);
    return false;
#endif
}

bool spectacle_qt_annotation_crop_canvas_locked(double x, double y, double width, double height)
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document) {
        return false;
    }
    document->cropCanvas(QRectF(x, y, width, height));
    return true;
#else
    Q_UNUSED(x);
    Q_UNUSED(y);
    Q_UNUSED(width);
    Q_UNUSED(height);
    return false;
#endif
}

void spectacle_qt_annotation_detach()
{
    if (g_repaintConnection) {
        QObject::disconnect(g_repaintConnection);
        g_repaintConnection = {};
    }
    if (g_syncTimer) {
        g_syncTimer->stop();
    }
    g_document.clear();
    g_repaintCount = 0;
}

int spectacle_qt_annotation_undo_depth()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    return document ? document->undoStackDepth() : 0;
#else
    return 0;
#endif
}

int spectacle_qt_annotation_redo_depth()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    return document ? document->redoStackDepth() : 0;
#else
    return 0;
#endif
}

int spectacle_qt_annotation_tool_type()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    return document && document->tool() ? int(document->tool()->type()) : -1;
#else
    return -1;
#endif
}

QString spectacle_qt_annotation_tool_type_name()
{
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = annotationDocument();
    if (!document || !document->tool()) {
        return QString();
    }
    const QMetaEnum metaEnum = QMetaEnum::fromType<AnnotationTool::Tool>();
    return QString::fromLatin1(metaEnum.valueToKey(int(document->tool()->type())));
#else
    return QString();
#endif
}
