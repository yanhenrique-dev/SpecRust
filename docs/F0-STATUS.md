# F0 — Status da preparação, baseline e spikes

- **Data:** 2026-12-24
- **Escopo:** F0 do `PLANO-MIGRACAO-RUST.md` (baseline + spikes + workspace/CI/ADRs)
- **Situação:** **F0 parcialmente concluída** — os 4 spikes técnicos passaram e o workspace/CI/ADRs estão prontos; faltam fixtures visuais/config geradas do oráculo e o build do snapshot 6.8.80 (ver “Pendências F0”).

## 1. Ambiente verificado (`fixtures/baseline/environment.txt`)

| Item | Valor |
|---|---|
| SO/sessão | Linux 7.3.9 (CachyOS), KDE Wayland, `WAYLAND_DISPLAY=wayland-1`, `DISPLAY=:0` |
| Rust | `rustc 1.100.1`, `cargo 1.100.1` |
| Qt / KF6 | Qt 6.12.1; KF6 6.33 (KConfig/Kirigami/KIO/KGlobalAccel) |
| KWin | 6.8.4 — expõe `org.kde.KWin.ScreenShot2`; **não** expõe `ScreenShot3` |
| Outros | KQuickImageEditor 0.7.0.1, KPipeWire 6.8.4, Tesseract 5.5.5 (`eng`, `osd`), FFmpeg 9.1 (libs dev presentes), GStreamer 1.28.10 (plugins parciais) |
| Spectacle instalado | 6.8.4 (`fixtures/help/spectacle-installed-help.txt`, `--version`) |

## 2. Baseline coletado

- `fixtures/help/spectacle-installed-help.txt` — ajuda real do Spectacle 6.8.4 (inclui `-t, --transientonly`, ausente no snapshot 6.8.80).
- `fixtures/dbus/kwin-screenshot2-introspect.xml` — introspecção real do ScreenShot2; `kwin-screenshot3-status.txt` = `unavailable`.
- `fixtures/dbus/spectacle-installed-introspect.xml` — introspecção real do objeto `/` do Spectacle 6.8.4: **9 métodos** de `org.kde.Spectacle` (sem `StartAgent`) + 4 sinais + interfaces padrão D-Bus. O XML do snapshot tem 10 métodos (inclui `StartAgent`); decisão em ADR-0013.
- `fixtures/dbus/kglobalaccel-shortcut-names.txt` — 10 nomes de atalhos registrados no componente `org_kde_spectacle_desktop`.
- `fixtures/desktop/` — `.desktop` (ações, traduções, metadados) e `spectacle.notifyrc` copiados do snapshot.
- `fixtures/baseline/spectacle.kcfg` — schema de configuração do snapshot.
- `fixtures/baseline/user-spectaclerc-keys.txt` — apenas **nomes** de grupos/chaves do `spectaclerc` real do usuário (valores redigidos): revelou o grupo `[Annotations]` (KQuickImageEditor) dentro do mesmo `spectaclerc`, além de `[General]`, `[GuiConfig]`, `[ImageSave]`, `[VideoSave]`, `[ViewerWindow]`. Plano/matriz atualizados com esse achado.
- Script reproduzível: `scripts/f0_baseline.sh`.
- `scripts/qt_date_probe.cpp` + `fixtures/baseline/qt-date-tokens-{c,pt_BR}.txt`: golden do Qt 6.12.1 real para os 32 tokens de data/hora (locale C e pt_BR) com timestamp `2019-03-22T20:43:25.123Z`; base para os testes do motor de filename na F1.

> Observação: a introspecção D-Bus ativou temporariamente o serviço `org.kde.Spectacle` (processo `spectacle --dbus`); o processo foi encerrado em seguida e os arquivos de configuração do usuário não foram modificados.

## 3. Spikes F0 — resultados

| # | Spike | Resultado | Evidência |
|---|---|---|---|
| 1 | CXX-Qt 0.10 + QML/Kirigami + objeto Rust | **PASS** | `spikes/cxx-qt-hello` (Cargo puro + `cxx-qt-build` 0.10 + Qt 6.12.1 do sistema) carregou QML com `import org.kde.kirigami` em `QT_QPA_PLATFORM=offscreen`; Timer QML chamou `bridge.increment()` e `bridge.reportReady(2)`. Log: `fixtures/spikes/cxx-qt-hello.log` (`SPIKE_QML_LOADED ... counter=2`, `SPIKE_READY qml=loaded rust_object=reachable counter=2`). Observação: Qt só mostrou `console.log`/`qWarning` com `QT_FORCE_STDERR_LOGGING=1`. |
| 2 | KWin ScreenShot2 via zbus + fd | **PASS** (ScreenShot2); ScreenShot3 não testável neste KWin | `spikes/kwin-shot` (zbus 5.19, `pipe2` + `OwnedFd`): `CaptureArea(0,0,64,64)` → 16.384 bytes, `format=16` (RGBX8888), `stride=256`, `scale=1`, `type=raw`, ~3 ms; `CaptureActiveScreen` → 8.294.400 bytes, 1920×1080, `stride=7680`, `scale=1`, `screen=HDMI-A-1`, ~16 ms. Metadados em `fixtures/baseline/kwin-shot2-{area,screen}.meta.json`; pixels descartados (nenhuma captura de tela foi mantida). |
| 3 | Gravação: KWin screencast + PipeWire + encoder | **PASS** (região 64×64, VP9/WebM) | `spikes/screencast-probe` (wayland-client 0.31 + XML `zkde-screencast-unstable-v1` v6, bind v5): `stream_region(0,0,64,64,1.0,embedded=2)` → `EVENT created node=77`. Frames consumidos via `gst-launch-1.0 pipewiresrc path=77 ! videoconvert ! I420 ! videorate ! 10fps ! fdsink` e codificados com `ffmpeg` (`libvpx-vp9`, CRF 35) em WebM: `ffprobe` = VP9, 64×64, 30 frames, 3,0 s, 1223 bytes. Gravação apagada após o probe. Log: `fixtures/spikes/recording-spike.log`. |
| 4 | QMenu C++ ancorado a botão QML em app híbrido | **PASS** | `spikes/menu-shim` (C++ Qt Widgets + Qt Quick): `QQuickView` carrega `menu.qml`, botão QML chama `menuHost.popup(openButton)`, `QMenu` abre em `anchor=114,124`, `visible=true`, 4 ações, ação “Salvar” disparada. Log: `fixtures/spikes/menu-shim.log`. |

### Consequências técnicas dos spikes

- **CXX-Qt 0.10** funciona com o Qt 6.12.1 do sistema e com Kirigami via import QML; o caminho Cargo puro (`cxx-qt-build` + `qt-build-utils`, `QMAKE=/usr/bin/qmake6`) é viável. A opção `qt-version` não foi necessária com Qt do sistema.
- **ScreenShot2** funciona sem prompt de permissão para o binário do spike e já entrega metadados suficientes; o backend KWin deve negociar ScreenShot3 e cair para ScreenShot2 (ADR-0004).
- **Gravação:** o protocolo Wayland v5 + PipeWire funcionam; o conjunto de plugins GStreamer instalado é insuficiente para contêineres/VP9/GIF/Opus, enquanto o FFmpeg tem todos os encoders necessários e libs de desenvolvimento. ADR-0006 atualizada: captura com wayland-client + pipewire-rs; codificação via FFmpeg (bibliotecas) como caminho principal, a validar por formato/áudio na F5.
- **Menus:** o padrão `QApplication` + `QQuickView` + `QMenu` ancorado em item QML funciona; o shim de menu é viável sem colocar regra de negócio em C++.

## 4. Workspace, CI e ADRs

- `Cargo.toml` (workspace, edition 2024, MSRV 1.100), `rust-toolchain.toml` (stable + rustfmt + clippy), `.gitignore`.
- `crates/spectacle-domain` (primeiro crate real): enums de captura/gravação com valores numéricos preservados, formatos de vídeo (extensão/áudio/`for_path`), flags de `ExportAction` e tabela dos **34 placeholders** de filename com flags; `#![forbid(unsafe_code)]`; **6 testes passando**.
  - `cargo test --workspace` → 6 passed.
  - `cargo clippy --workspace --all-targets -- -D warnings` → limpo.
  - `cargo fmt --all -- --check` → limpo.
- `.github/workflows/ci.yml` — fmt + clippy + test (workspace) e job informativo de `cargo audit`.
- `docs/adr/0001..0013` — 13 ADRs registradas (Trilha A, CXX-Qt/shims, KQuickImageEditor externo, KWin ScreenShot3/2, x11rb, gravação, config, sem DB, i18n, unsafe, Tokio/Qt, CLI `-t`, D-Bus `StartAgent`).
- Snapshot `fixtures/` e spikes `spikes/` versionáveis (os `target/`/`build/` são ignorados).

## 5. Pendências para fechar a F0

1. **Build do oráculo C++ 6.8.80** (ou justificativa registrada para usar 6.8.4 instalado + análise estática do snapshot): tentar configurar/compilar `../spectacle-master` com Qt 6.12/KF 6.33; se faltar `ScreenShot3` só afeta runtime E2E.
2. **Fixtures visuais:** capturas de referência de DialogPage (2 abas), Viewer (normal/editando/vídeo), Overlay (4 estados), Preferências (4 páginas), menus — idealmente em sessão controlada/offscreen ou runner gráfico; nenhuma foi gerada ainda.
3. **Fixtures de config geradas pelo C++:** arquivo default e com cada opção alterada em `XDG_CONFIG_HOME` isolado (requer executar o C++ com display controlado ou Xvfb, ausente neste ambiente; Xwayland existe, Xvfb não instalado).
4. **ScreenShot3 E2E:** obter KWin compatível (build/VM/CI) para validar o backend ScreenShot3.
5. **Gravação:** validar H.264/MP4, WebP animado, GIF e áudio sistema/microfone (spike F0 cobriu VP9/WebM de região sem áudio); decidir binding FFmpeg (ffmpeg-next/FFI) na F5.
6. **Cargas de teste adicionais:** `cargo-nextest`, `cargo-deny`, `cargo-audit` não estão instalados localmente (o CI tem `cargo audit`).

## 6. Próximo passo sugerido

- **F1:** implementar o motor de filename (formatação dos 34 placeholders, limpeza de `<title>`, numeração `<#>`, truncamento 230, locale) e começar a configuração compatível com `spectaclerc`; em paralelo, fechar as pendências 1–2 da F0.
