# ADR-0008: Sem banco de dados; estado em memória, config e temp workspace

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

Manter o modelo do v1: `specrustrc`, diretório temporário `$TMPDIR/SpecRust.XXXXXX` com lock, sem servidor de estado.

## Justificativa / evidência

Simplicidade e formato KConfig alinhado à base upstream.
