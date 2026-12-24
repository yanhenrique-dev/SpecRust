# ADR-0010: `#![forbid(unsafe_code)]` nos crates próprios

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

`unsafe` permitido somente em módulos FFI mínimos e revisados (Tesseract, PipeWire/GStreamer, ponte Qt/ScreenShot2). Validar tamanhos de mmap/fds, limites de imagem e entradas não confiáveis.

## Justificativa / evidência

Reduz risco de regressão de memória.
