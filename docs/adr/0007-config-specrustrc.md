# ADR-0007: Configuração própria `specrustrc`

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

Ler/escrever o `specrustrc` (formato KConfig) com escrita atômica e preservação de chaves desconhecidas. Grupo `[Annotations]` (KQuickImageEditor) vive no mesmo arquivo — formato verificado no KDE Spectacle 6.8.4 real. Reproduzir as 5 migrações kconf_update como parte do formato KConfig (após o rebrand completo o arquivo não é mais compartilhado com o C++).

## Justificativa / evidência

Mantém o formato KConfig e as migrações da base upstream; o rebrand completo usa `specrustrc` separado do `spectaclerc` do C++.
