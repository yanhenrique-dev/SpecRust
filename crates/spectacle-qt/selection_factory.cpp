#include "selection_factory.h"

#include "spectacle-qt/src/selection.cxxqt.h"

std::size_t spectacle_qt_create_selection_object()
{
    return reinterpret_cast<std::size_t>(new spectacle_qt::Selection());
}

void spectacle_qt_destroy_selection_object(std::size_t selection)
{
    delete reinterpret_cast<spectacle_qt::Selection *>(selection);
}
