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

## `spectacle-config` (novo)

Crate criado em `crates/spectacle-config`:

- `KConfigFile` (`src/kconfig.rs`): parser/renderizador INI compatível com KConfig 6.33, guardando valores **crus** (escapados) para preservar chaves desconhecidas byte a byte; grupos/chaves ordenados como o KConfig; helpers de escape/unescape de strings, listas (`\,`), `RectF` e `Url`.
- `Settings` (`src/settings.rs`): todos os 32 campos do `spectacle.kcfg` tipados (enums, bools, int, f64, string, lista, `RectF`, `CaptureMode`, `VideoFormat`) com defaults fiéis; aliases legados aceitos (`UseLastUsedCapturemode`, `UntilSpectacleIsClosed`, `DefaultFormat`, valores numéricos); localização padrão via `user-dirs.dirs` (XDG Pictures/Videos, com fallback `$HOME/Pictures`/`Videos`) e respeito a `translatedScreenshotsFolder`/`translatedScreencastsFolder` quando a localização não está definida.
- `SettingsStore`: abre `spectaclerc` (arquivo ausente → defaults), preserva grupos desconhecidos (`[Annotations]`, `[ViewerWindow]`, futuros), aplica apenas as chaves conhecidas ao salvar, escreve atomicamente (tmp + fsync + rename, permissão `0600` em Unix) e cria diretórios.
- Ferramenta de inspeção somente leitura: `cargo run -p spectacle-config --example inspect_spectaclerc`.

### Evidências

- `cargo test -p spectacle-config`: **18 testes passando**.
- Round-trip exato do fixture gerado pelo KConfig 6.33 real (`fixtures/baseline/kconfig-serialization-probe.rc`): escape de string, lista, `RectF(1.5,2.25,300,400)`, URL com espaços, ordenação de grupos/chaves.
- Teste com `spectaclerc` real do usuário (somente leitura, `inspect_spectaclerc`): 6 grupos reconhecidos, `autoSaveImage=true`, `clipboardGroup=PostScreenshotDoNothing`, template `Captura_de_tela_<yyyy><MM><dd>_<HH><mm><ss> em <title>`, `preferredImageFormat=png`, `imageCompressionQuality=100`, `preferredVideoFormat=WebmVp9` (`WebM_VP9`), `[Annotations]` e `[ViewerWindow]` preservados.
- Salvar com grupos/valores desconhecidos mantém `[Annotations]`, `[FutureGroup]`, `translatedScreenshotsFolder`, `translatedScreencastsFolder` e `[ViewerWindow]`.

## Migrações `kconf_update` (concluídas)

Arquivo: `crates/spectacle-config/src/migrations.rs` (+ integração automática em `SettingsStore::open`).

- `24.02.0-video_format`: remove `GuiConfig/videoFormat`, esvazia/remove o grupo `Save` (descartando `defaultVideoSaveLocation`, `defaultSaveVideoFormat`, `saveVideoFormat`), copia o restante para `ImageSave` e renomeia `defaultSaveLocation` → `imageSaveLocation`, `compressionQuality` → `imageCompressionQuality`, `defaultSaveImageFormat` → `preferredImageFormat`, `saveFilenameFormat` → `imageFilenameFormat`, `lastSaveLocation` → `lastImageSaveLocation`, `lastSaveAsLocation` → `lastImageSaveAsLocation`.
- `24.02.0-keep_old_save_location`: se o arquivo foi criado até `2024-02-28T00:00:00Z` (birth time, limiar `1709078400`), preenche `imageSaveLocation` com `Pictures/` e `videoSaveLocation` com `Videos/` quando a chave está ausente/vazia (não sobrescreve valores existentes).
- `24.02.0-rename_settings`: renomeia as chaves legadas de `General`, `GuiConfig`, `ImageSave`, `VideoSave` e corrige os valores `UseLastUsedCapturemode` → `UseLastUsedCaptureMode` e `UntilSpectacleIsClosed` → `UntilClosed` (semântica de `replaceEntryKeys`/`replaceEntryValues`: sobrescreve o destino e remove a chave antiga).
- `24.02.0-keep_old_filename_templates`: para arquivos antigos, preenche templates padrão `Screenshot_<...>`/`Screencast_<...>` quando ausentes/vazios.
- `24.05.2-change_placeholder_format`: converte os 11 tokens `%` no mapa do C++ e `%(\d*)d` → `<#>` com padding. **Achado:** no formato legado `%d` era numeração sequencial (vira `<#>`), não dia; o dia era `%D` → `<dd>`. O teste foi ajustado para o comportamento real do C++.
- Ordem e idempotência iguais a `kconf_update/spectacle.upd`; `MigrationId::kconf_update_id()` expõe os IDs oficiais; `SettingsStore::applied_migrations()` informa o que foi aplicado em memória na abertura.
- `SettingsStore::save()` persiste o arquivo já migrado e as chaves tipadas; reabrir não reaplica migrações.

### Evidências (migrações)

- `cargo test -p spectacle-config`: **27 testes passando**; workspace: **46 testes** (27 config + 19 domain).
- Testes cobrem cada migração isoladamente, ordem, idempotência, birth time antigo/novo/ausente, valor existente preservado, token já presente, template vazio, e o fluxo completo `open` (migra) → `save` → `open` (sem migrações).

## Geometria (concluída)

Arquivo: `crates/spectacle-domain/src/geometry.rs` — porte de `Geometry.cpp/Geometry.h`:

- `RectF` com semântica `QRectF` (largura/altura negativas, `set_left/right/top/bottom`, `move_*`, `normalized`, `adjusted`, `contains`, `intersects`, `intersected`, `united`), `PointF`, `SizeF`, `Axes` (Orientações), `Platform { X11, Wayland }`.
- Todas as funções do header: `dpx`, `dpr_round(_point)`, `dpr_ceil`, `dpr_floor`, mapeamentos `map_from_platform_*`/`map_to_platform_*`, `logical_screens_rect`, `platform_unified_rect`, `raw_size`, `rect_normalized(_xywh)`, `rect_adjusted(_visually)`, `rect_scaled`, `rect_intersected`, `rect_bounded(_xywh)`, `rect_clipped`, `rect_contains_*`, `ellipse_contains_*`, `rect_intersects_*`, `is_empty_*`, `is_null_*`.
- **9 testes novos** (28 no total em `spectacle-domain`): helpers de DPR, semântica de bordas/negativos, mapeamento X11×Wayland, união de telas (incluindo a regra X11 de escalar só o top-left), ajuste visual, interseção/contains, `rect_bounded` e `rect_clipped` com retângulo vazio Qt (largura negativa), elipse, vazio/nulo.

## Ponte QML `Settings` + formatter `QLocale` (spike validado)

Spike: `spikes/cxx-qt-settings` (CXX-Qt 0.10 + Qt 6.12.1 + Kirigami + QML + shim C++ `qlocale_shim`).

- `QmlSettings` (QObject Rust) lê o `spectaclerc` via `spectacle-config`, expõe propriedades (`autoSaveImage`, `includePointer`, `imageFilenameTemplate`, `filenamePreview`, `savedPath`) e invocáveis (`setAutoSave`, `updateIncludePointer`, `setTemplate`, `saveNow`, `reportReady`).
- Formatter `QtLocaleDateFormatter` implementa a porta `DateTimeFormatter` chamando `QLocale::system().toString(QDateTime, token)` via shim C++ (`qt_format_date_token`), e o preview usa o motor de filename Rust.
- Execução offscreen (`QT_QPA_PLATFORM=offscreen LC_ALL=pt_BR.UTF-8`, config isolado): QML leu `autoSave=false template=Old_<yyyy>`, alterou o template para `Foto_<dddd>_<dd>_<MMMM>_<yyyy>_<HH><mm><ss>_<title>`, salvou e o preview retornou **`Foto_sexta-feira_22_março_2019_204325_Spectacle`**; o arquivo salvo ficou com `autoSaveImage=true`, `includePointer=true`, template novo, grupo desconhecido `[Custom] keepMe=1` preservado e permissão `0600`. Log: `fixtures/spikes/cxx-qt-settings.log`.
- Observações CXX-Qt: métodos invocáveis não podem colidir com setters gerados de `qproperty` (ex.: `setIncludePointer`); parâmetro não pode se chamar `template` (palavra reservada C++); campos de propriedade `camelCase` geram setters `set_...` com a mesma grafia; estado extra mutável usar `RefCell` (DerefMut não é exposto).
- A promoção do spike para `crates/spectacle-qt` (fonte QML real, todos os campos) acontece na F3; o `spectacle-qt` não entra no workspace ainda para não exigir Qt 6.12 no CI base.

### Pendências restantes da F1

- Promover o spike `cxx-qt-settings` para a ponte oficial (`crates/spectacle-qt`) com todos os campos do `Settings` e o formatter `QLocale` ligados ao QML real (F3).
- Integração do filename/config com o fluxo real de exportação (F4).
