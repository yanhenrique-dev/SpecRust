#pragma once

// Selftest offscreen da F6.1: toolbar/opções do editor de anotações
// (KQuickImageEditor real + QML) e AnnotationBridge (debounce 400 ms,
// syncExportImage, renderToImage + logicalXY, nova captura e cropCanvas).
int spectacle_qt_annotation_selftest();
// ANN-38: verifica num processo novo a leitura de [Annotations] persistido no
// SPECTACLE_CONFIG pelo AnnotationConfig do KQuickImageEditor.
int spectacle_qt_annotation_session_check();
