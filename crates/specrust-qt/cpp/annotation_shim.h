#pragma once

#include <QImage>
#include <QRectF>
#include <QString>
#include <QVariant>

// Ponte C++ do AnnotationDocument (KQuickImageEditor) para a F6:
// conecta repaintNeeded -> timer 400 ms single-shot -> renderToImage() +
// logicalXY -> ExportManager.setImage(), como em SpectacleCore.cpp.

bool specrust_qt_annotation_available();
class QWindow;

// Diálogos de fonte/cor não modais (QFontDialog/QColorDialog) com o alvo
// (tool vs item selecionado) e commitChanges() equivalentes a
// SpecRustWindow::showFontDialog/showColorDialog.
bool specrust_qt_annotation_show_font_dialog(QWindow *transient_parent,
                                              const QVariant &document);
bool specrust_qt_annotation_show_color_dialog(QWindow *transient_parent,
                                               const QVariant &document,
                                               int option);

// Anexa o AnnotationDocument (QVariant com QObject*); reconecta o timer e o
// signal repaintNeeded. Retorna false se o documento for inválido.
bool specrust_qt_annotation_attach(const QVariant &document);
bool specrust_qt_annotation_attached();
QVariant specrust_qt_annotation_document_variant();

// ANN-38: [Annotations] persistido pelo AnnotationConfig do KQuickImageEditor
// no mesmo specrustrc do SpecRust (KConfig main config name).
void specrust_qt_annotation_init_config(const QString &path);
bool specrust_qt_annotation_config_available();
bool specrust_qt_annotation_save_config();
bool specrust_qt_annotation_reload_config();
QString specrust_qt_annotation_config_value(const QString &key);

// introspecção para probes
bool specrust_qt_annotation_timer_active();
int specrust_qt_annotation_sync_count();
int specrust_qt_annotation_repaint_count();

// SpecRustCore.syncExportImage(): render imediato se o timer estiver ativo.
bool specrust_qt_annotation_sync_now();

// Render imediato (ignora o timer) com logicalXY do canvasRect -> ExportManager.
bool specrust_qt_annotation_render_to_export();
QVariant specrust_qt_annotation_render_image();

// Nova captura: limpa anotações, define a imagem base, atualiza export image
// e para o timer de sync.
bool specrust_qt_annotation_new_capture_from_file(const QString &path);
bool specrust_qt_annotation_new_capture_from_image(const QVariant &image);

// Aceite da região: cropCanvas(rect) e sync imediato (repaint -> timer -> force).
bool specrust_qt_annotation_crop_canvas(double x, double y, double width, double height);
bool specrust_qt_annotation_crop_canvas_locked(double x, double y, double width, double height);

void specrust_qt_annotation_detach();

// Helpers de probe/depuração.
int specrust_qt_annotation_undo_depth();
int specrust_qt_annotation_redo_depth();
QString specrust_qt_annotation_tool_type_name();
int specrust_qt_annotation_tool_type();
