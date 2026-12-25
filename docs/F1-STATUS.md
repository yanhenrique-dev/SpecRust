# F1 — Status (início): motor de filename

- **Data:** 2026-12-24
- **Escopo iniciado:** motor de filename do `ExportManager` (C++ 6.8.80) portado para `spectacle-domain`.
- **Situação:** motor + testes concluídos; configuração (`spectaclerc`), migrações e ponte QML `Settings` ainda pendentes.

## Implementado

Arquivo: `crates/spectacle-domain/src/filename_engine.rs` (+ exportações em `lib.rs`).

- `format_filename(template, timestamp, window_title, save_location, formatter, list_files)` com a mesma ordem do C++:
  1. `<title>` (troca `/` por `_`; se vazio/ausente, remove placeholder + separadores via porte de `removePlaceholderAndSeparators`, incluindo subpastas e os casos de `FilenameTest::testWindowTitle`);
  2. colapso de `/` duplicados;
  3. substituição dos 29 tokens `IsQDateTime` via porta `DateTimeFormatter` + `<h>`, `<hh>` (12h sem zero/dois dígitos) e `<UnixTime>`;
  4. numeração sequencial `<#>`, `<##>`, … com busca de arquivos no diretório base (ou subpasta do template) via callback `list_files`, considerando o maior número encontrado e padding conforme `#`;
  5. trim de `/` iniciais/finais, fallback `"Screenshot"` e truncamento em 230 caracteres.
- `DateTimeFormatter` é uma porta: a casca Qt injetará `QLocale::system().toString(QDateTime, token)` para paridade exata de locale; o crate puro traz `EnglishDateTimeFormatter` (UTC, locale C) usado em testes/headless.
- `spectacle-domain` agora depende de `chrono` (sem `clock`) e `regex`; `tempfile` apenas em dev-dependencies.

## Testes e evidências

- `cargo test -p spectacle-domain`: **19 testes passando** (6 anteriores + 13 novos).
- `FilenameTest` do C++ portado: `testStrings`, `testDateTokens`, `testWindowTitle` (15 comparações com/sem título), `testNumbering` (5 formatos + 3 cenários com arquivos reais em `tempfile`), `testCombined`.
- Golden real do Qt 6.12.1 (`fixtures/baseline/qt-date-tokens-c.txt`, gerado por `scripts/qt_date_probe.cpp`): os 29 tokens de data/hora do formatter inglês comparados linha a linha; `z/zz/zzz` sem milissegundos (0/0/000) e com 123 ms (123/123/123) validados contra o Qt real.
- Extras: numeração em subpasta do template (`sub/shot_<#>.png`), regex considerando apenas o nome do arquivo e padding mínimo (`<####>` ignora `shot_8.png`), truncamento 230, título com barras, formatter customizado pt_BR (sexta-feira/março/Horário Universal Coordenado).
- `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.

## Observações de paridade

- O truncamento do C++ (`QString::truncate(230)`) conta unidades UTF-16; o Rust trunca por `char` (230 escalares Unicode). Para nomes BMP (caso comum) o resultado é idêntico; diferença possível apenas com pares substitutos (emoji) — registrar teste/ajuste quando o adaptador de filesystem for integrado.
- A busca por `fileNames.filter(fileNumberRE)` do C++ é não ancorada; o regex Rust replica isso e usa o grupo 1 como número.
- `UnixTime` no C++ **não** tem flag `IsQDateTime` (substituído manualmente dentro do bloco de timestamp válido); a tabela Rust foi corrigida (29 tokens `IsQDateTime`, 34 no total).

## Pendências da F1

1. `spectacle-config`: schema completo (`spectaclerc`), defaults, leitura/escrita KConfig-compatível, preservação de chaves desconhecidas, grupo `[Annotations]`.
2. Migrações dos 5 `kconf_update` (24.02.0 / 24.05.2) com testes de arquivos legados.
3. Ponte QML `Settings` (CXX-Qt) + formatter de data baseado em `QLocale`.
4. Testes de propriedades para geometria (`Geometry.cpp`) e integração com export.
