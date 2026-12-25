#pragma once

#include <cstddef>

// Cria/destroi os QObjects VideoPlatform/ImagePlatform (propriedades CONSTANT
// de SpectacleCore; backend fake da F3).
std::size_t spectacle_qt_create_video_platform_object();
void spectacle_qt_destroy_video_platform_object(std::size_t video_platform);
