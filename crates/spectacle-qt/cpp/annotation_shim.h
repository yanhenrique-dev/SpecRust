#pragma once

#include <QImage>
#include <QRectF>
#include <QString>
#include <QVariant>

// Ponte C++ do AnnotationDocument (KQuickImageEditor) para a F6:
// conecta repaintNeeded -> timer 400 ms single-shot -> renderToImage() +
// logicalXY -> ExportManager.setImage(), como em SpectacleCore.cpp.

bool spectacle_qt_annotation_available();
class QWindow;

// Diálogos de fonte/cor não modais (QFontDialog/QColorDialog) com o alvo
// (tool vs item selecionado) e commitChanges() equivalentes a
// SpectacleWindow::showFontDialog/showColorDialog.
bool spectacle_qt_annotation_show_font_dialog(QWindow *transient_parent,
                                              const QVariant &document);
bool spectacle_qt_annotation_show_color_dialog(QWindow *transient_parent,
                                               const QVariant &document,
                                               int option);

// Anexa o AnnotationDocument (QVariant com QObject*); reconecta o timer e o
// signal repaintNeeded. Retorna false se o documento for inválido.
bool spectacle_qt_annotation_attach(const QVariant &document);
bool spectacle_qt_annotation_attached();
QVariant spectacle_qt_annotation_document_variant();

// ANN-38: [Annotations] persistido pelo AnnotationConfig do KQuickImageEditor
// no mesmo spectaclerc do Spectacle (KConfig main config name).
void spectacle_qt_annotation_init_config(const QString &path);
bool spectacle_qt_annotation_config_available();
bool spectacle_qt_annotation_save_config();
bool spectacle_qt_annotation_reload_config();
QString spectacle_qt_annotation_config_value(const QString &key);

// introspecção para probes
bool spectacle_qt_annotation_timer_active();
int spectacle_qt_annotation_sync_count();
int spectacle_qt_annotation_repaint_count();

// SpectacleCore.syncExportImage(): render imediato se o timer estiver ativo.
bool spectacle_qt_annotation_sync_now();

// Render imediato (ignora o timer) com logicalXY do canvasRect -> ExportManager.
bool spectacle_qt_annotation_render_to_export();
QVariant spectacle_qt_annotation_render_image();

// Nova captura: limpa anotações, define a imagem base, atualiza export image
// e para o timer de sync.
bool spectacle_qt_annotation_new_capture_from_file(const QString &path);
bool spectacle_qt_annotation_new_capture_from_image(const QVariant &image);

// Aceite da região: cropCanvas(rect) e sync imediato (repaint -> timer -> force).
bool spectacle_qt_annotation_crop_canvas(double x, double y, double width, double height);
bool spectacle_qt_annotation_crop_canvas_locked(double x, double y, double width, double height);

void spectacle_qt_annotation_detach();

// Helpers de probe/depuração.
int spectacle_qt_annotation_undo_depth();
int spectacle_qt_annotation_redo_depth();
QString spectacle_qt_annotation_tool_type_name();
int spectacle_qt_annotation_tool_type();
