#pragma once

#include <QString>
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
