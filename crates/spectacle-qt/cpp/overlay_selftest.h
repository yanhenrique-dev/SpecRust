#pragma once

// Executa o selftest offscreen do CaptureOverlay real: carrega o QML, envia
// eventos sintéticos pelo eventFilter do CaptureWindow, verifica o estado do
// SelectionEditor e propriedades QML. Retorna o número de falhas.
int spectacle_qt_overlay_selftest();
