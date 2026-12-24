# ADR-0012: 23 opções do snapshot + alias legado `-t/--transientonly`

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

A CLI Rust implementa as 23 opções do snapshot 6.8.80 e aceita `-t/--transientonly` (existente no 6.8.4 instalado) como alias depreciado por uma versão, com aviso no stderr.

## Justificativa / evidência

Evita quebrar scripts existentes.
