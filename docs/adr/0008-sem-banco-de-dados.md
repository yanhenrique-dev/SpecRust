# ADR-0008: Sem banco de dados; estado em memória, config e temp workspace

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

Manter o modelo do v1: `spectaclerc`, diretório temporário `$TMPDIR/Spectacle.XXXXXX` com lock, sem servidor de estado.

## Justificativa / evidência

Simplicidade e compatibilidade.
