# ADR-0007: Configuração compatível com `spectaclerc`

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

Ler/escrever o mesmo `spectaclerc` com escrita atômica e preservação de chaves desconhecidas. Grupo `[Annotations]` (KQuickImageEditor) vive no mesmo arquivo — verificado no Spectacle 6.8.4 real. Reproduzir as 5 migrações kconf_update.

## Justificativa / evidência

Garante rollback bidirecional C++ ↔ Rust.
