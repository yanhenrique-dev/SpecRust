#pragma once

#include <cstddef>

// Cria/destroi o QObject Selection em C++ (o objeto pertence ao
// SelectionEditor; o Rust guarda o ponteiro cru e libera no Drop).
std::size_t spectacle_qt_create_selection_object();
void spectacle_qt_destroy_selection_object(std::size_t selection);
