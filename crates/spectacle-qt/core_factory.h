#pragma once

#include <QString>
#include <QStringList>
#include <QVariant>
#include <cstddef>
#include <cstdint>

// Cria/destroi os QObjects VideoPlatform/ImagePlatform (propriedades CONSTANT
// de SpectacleCore; backend fake da F3).
std::size_t spectacle_qt_create_video_platform_object();
void spectacle_qt_destroy_video_platform_object(std::size_t video_platform);

// Fiação platformas -> modelos QML (equivalente aos connects
// ImagePlatform::supportedGrabModesChanged / VideoPlatform::supportedRecordingModesChanged
// feitos nos construtores de CaptureModeModel/RecordingModeModel no C++).
void spectacle_qt_register_capture_mode_model(std::size_t model);
void spectacle_qt_register_recording_mode_model(std::size_t model);
void spectacle_qt_register_video_format_model(std::size_t model);
void spectacle_qt_broadcast_capture_modes(int modes);
void spectacle_qt_broadcast_recording_modes(int modes);
void spectacle_qt_broadcast_video_formats(int formats);

// InlineMessageModel (singleton QML): registro para pushes a partir do
// ExportManager/KIO sem depender de engine QML.
void spectacle_qt_register_inline_message_model(std::size_t model);
void spectacle_qt_inline_message_push(const QString &text,
                                      const QVariant &data,
                                      int type,
                                      int subtype,
                                      int controls,
                                      int behaviors);
void spectacle_qt_inline_message_push_spec(const QString &text,
                                           int type,
                                           int subtype,
                                           int controls,
                                           int behaviors);

// ExportManager real (singleton QML): registro para ações do ExportMenu.
void spectacle_qt_register_export_manager(std::size_t manager);
// SpectacleCore (singleton QML): atualização do tempo de gravação/vídeo atual.
void spectacle_qt_register_spectacle_core(std::size_t core);
void spectacle_qt_core_update_recorded_time(std::int64_t ms, const QString &text);
void spectacle_qt_core_set_recording_video(const QString &path);
QString spectacle_qt_export_manager_export_recording(const QString &inputUrl,
                                                      const QString &modeLabel);
void spectacle_qt_inline_message_push_text(const QString &text, int type, int subtype);
bool spectacle_qt_export_manager_invoke_print();
bool spectacle_qt_export_manager_invoke_open_with(int index);
bool spectacle_qt_export_manager_invoke_open_with_dialog();
bool spectacle_qt_export_manager_invoke_share();

// AnnotationBridge (F6): alimenta o ExportManager com imagens renderizadas do
// AnnotationDocument e lê a imagem atual para OCR/drag.
void spectacle_qt_export_manager_set_image(const QVariant &image);
QVariant spectacle_qt_export_manager_current_image();
bool spectacle_qt_export_manager_image_valid();
void spectacle_qt_export_manager_update_timestamp();

// Callbacks do worker Tesseract (ocr_shim.cpp) para o SpectacleCore Rust.
void spectacle_qt_core_ocr_init_finished(bool success,
                                         const QStringList &available,
                                         const QStringList &active);
void spectacle_qt_core_ocr_languages_changed(const QStringList &active, bool success);
void spectacle_qt_core_ocr_image_processed(const QString &text,
                                           const QStringList &active,
                                           bool success);
void spectacle_qt_core_ocr_timeout();

// Estado/catálogo OCR para o ExportMenu ("Extract Text by Language").
bool spectacle_qt_core_ocr_available();
int spectacle_qt_core_ocr_status();
QStringList spectacle_qt_core_ocr_language_codes();
QStringList spectacle_qt_core_ocr_language_names();
bool spectacle_qt_core_start_ocr_with_language(const QString &language_code);

// Wrappers com nomes próprios para o bridge SpectacleCore (evitam duplicar
// símbolos cxxbridge já expostos por ExportManager/Settings).
void spectacle_qt_core_clipboard_set_text(const QString &text);
void spectacle_qt_core_hold_event_loop();
void spectacle_qt_core_release_event_loop();
void spectacle_qt_core_schedule_call(std::size_t owner, int delay_ms, const QString &method);
