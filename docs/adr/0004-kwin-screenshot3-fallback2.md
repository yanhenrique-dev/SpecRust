# ADR-0004: Backend KWin com ScreenShot3 + fallback ScreenShot2

- **Status:** Aceita (ScreenShot2 validado em F0)
- **Data:** 2026-12-24

## Decisão

Detectar `org.kde.KWin.ScreenShot3`; se ausente, usar `org.kde.KWin.ScreenShot2`. O snapshot 6.8.80 usa ScreenShot3, mas o KWin 6.8.4 local só expõe ScreenShot2 (spike `spikes/kwin-shot` capturou área 64×64 e tela 1920×1080 com metadados `format=16`, `stride`, `scale`, `screen`).

## Justificativa / evidência

Compatibilidade com o ambiente local e versões mais antigas do Plasma; diferenças de opções (ex.: `native-size`) documentadas e testadas.
