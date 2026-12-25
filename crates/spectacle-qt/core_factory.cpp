#include "core_factory.h"

#include "spectacle-qt/src/core.cxxqt.h"

std::size_t spectacle_qt_create_video_platform_object()
{
    return reinterpret_cast<std::size_t>(new spectacle_qt::VideoPlatform());
}

void spectacle_qt_destroy_video_platform_object(std::size_t video_platform)
{
    delete reinterpret_cast<spectacle_qt::VideoPlatform *>(video_platform);
}
