#pragma once

#include <cstddef>

// Cria/destroi os QObjects VideoPlatform/ImagePlatform (propriedades CONSTANT
// de SpectacleCore; backend fake da F3).
std::size_t spectacle_qt_create_video_platform_object();
void spectacle_qt_destroy_video_platform_object(std::size_t video_platform);

// Fiação platformas -> modelos QML (equivalente aos connects
// ImagePlatform::supportedGrabModesChanged / VideoPlatform::supportedRecordingModesChanged
// feitos nos construtores de CaptureModeModel/RecordingModeModel no C++).
void spectacle_qt_register_capture_mode_model(std::size_t model);
void spectacle_qt_register_recording_mode_model(std::size_t model);
void spectacle_qt_broadcast_capture_modes(int modes);
void spectacle_qt_broadcast_recording_modes(int modes);
