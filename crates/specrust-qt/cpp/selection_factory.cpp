#include "selection_factory.h"

#include "specrust-qt/src/selection.cxxqt.h"

std::size_t specrust_qt_create_selection_object()
{
    return reinterpret_cast<std::size_t>(new specrust_qt::Selection());
}

void specrust_qt_destroy_selection_object(std::size_t selection)
{
    delete reinterpret_cast<specrust_qt::Selection *>(selection);
}
