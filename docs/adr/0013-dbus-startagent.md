# ADR-0013: D-Bus — 9 métodos do adaptador + `StartAgent`

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

Implementar os 9 métodos e 4 sinais implementados pelo Spectacle 6.8.4/6.8.80 (introspecção real em `fixtures/dbus/spectacle-installed-introspect.xml`). O método `StartAgent` existe apenas no XML do snapshot (sem slot no adaptador e ausente na introspecção do 6.8.4): implementar como equivalente a `OpenWithoutScreenshot` (abre a GUI sem capturar), documentado e testado.

## Justificativa / evidência

Mantém compatibilidade com o XML publicado sem inventar comportamento destrutivo.
