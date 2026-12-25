# F2 — Status (início): captura de imagem

- **Data:** 2026-12-25
- **Escopo iniciado:** contratos de captura (`spectacle-capture`) e backend KWin (`spectacle-capture-kwin`), com ScreenShot2 validado ao vivo e ScreenShot3 implementado a partir do código C++ 6.8.80.
- **Situação:** captura KWin básica funcional; falta XCB, orquestração de modos/atraso/on-click, composição multi-monitor e ScreenShot3 E2E.

## Crates criados

### `crates/spectacle-capture` (contratos puros, sem D-Bus)

- `PixelFormat`: mapeia valores de `QImage::Format` do KWin (4=RGB32, 16=RGBX8888, 17=RGBA8888, 18=RGBA8888_Premultiplied, outros = `Other(u32)`).
- `CapturedImage`: bytes crus + `width`, `height`, `stride`, `format`, `scale`, `capture_type`, `screen`, `caption`; `validate()` (dimensões, `stride >= width*4`, tamanho do buffer, `scale > 0`); `to_rgba8()` com respeito a padding de `stride`, troca B/R para RGB32 little-endian, descarte de alpha para RGBX, unpremultiply para RGBA premultiplicado.
- `CaptureOptions` (cursor/decorações/sombra/native size), `CaptureArea`, `InteractiveKind`, `CaptureError`, e a trait `CaptureBackend` (`capture_workspace`, `capture_active_screen`, `capture_screen`, `capture_active_window`, `capture_interactive`, `capture_area`).
- **5 testes** (formatos, conversões, padding, validação, formato não suportado).

### `crates/spectacle-capture-kwin` (zbus 5.19)

- `KWinBackend`: conecta à sessão, detecta `ScreenShot3` por introspecção e cai para `ScreenShot2` (KWin 6.8.4 local só tem ScreenShot2).
- **ScreenShot2:** pipe anônimo (`std::io::pipe`, sem `unsafe`), fd de escrita via `zvariant::OwnedFd`, chamadas `CaptureWorkspace`, `CaptureActiveScreen`, `CaptureScreen`, `CaptureActiveWindow`, `CaptureInteractive`, `CaptureArea`; lê o pipe até EOF e faz parse do mapa `a{sv}` (aceita `u32`/`i32`/`u64`).
- **ScreenShot3:** mesmos métodos com as assinaturas do C++ (fd + metadata no retorno, opções com flags); opções seguem `screenShotFlagsToVardict`: `include-cursor` só quando true, `include-decoration` só quando true, `include-shadow` sempre, `native-resolution` quando true.
- **Correção em relação ao spike F0:** a chave correta de resolução nativa é `native-resolution` (o spike usou `native-size`, que era ignorado pelo KWin); o crate já usa a chave correta.
- Erros de cancelamento mapeados para `CaptureError::Cancelled` (`org.kde.KWin.ScreenShot3.Error.Cancelled`, `ScreenShot2.Error.Cancelled`, `org.kde.KWin.Error.UserCancel`); demais erros D-Bus preservam nome + detalhe.
- **4 testes** (opções V2/V3, parse de metadata do ScreenShot2 64×64/stride 256/format 16, metadata com i32/default scale, rejeição de metadata ausente/buffer curto).

## Evidência ao vivo (exemplo `kwin_capture_probe`)

Comando: `cargo run -q -p spectacle-capture-kwin --example kwin_capture_probe`
Log: `fixtures/spikes/kwin-capture-crate.log`.

```text
backend=kwin-screenshot2 version=ScreenShot2
area=64x64 width=64 height=64 stride=256 format=16 scale=1 bytes=16384 rgba_bytes=16384
active_screen width=1920 height=1080 stride=7680 format=16 scale=1 screen=Some("HDMI-A-1") bytes=8294400 rgba_bytes=8294400 expected_rgba=8294400
```

Nenhum pixel foi salvo ou impresso — apenas metadados e tamanhos; a conversão RGBA foi validada em memória.

## XCB backend (novo crate `spectacle-capture-xcb`)

Arquivo: `crates/spectacle-capture-xcb/src/lib.rs` (x11rb 0.13.2 com features `randr` e `xfixes`, sem `unsafe`).

- **Conexão e capacidades:** `XcbBackend::connect()`, monitores via RandR `get_monitors` (fallback raiz), `supported_grab_modes()` = `GrabModeSet::xcb(n)` (bits 93 com 1 monitor: AllScreens, ActiveWindow, WindowUnderCursor, TransientWithParent, PerScreenImageNative; com >1 adiciona CurrentScreen) e `supported_shutter_modes()` = Immediate|OnClick (bits 3).
- **Modos:** `capture_workspace`, `capture_area` (recortado à raiz), `capture_active_screen` (monitor sob o cursor via RandR), `capture_screen` (por nome do monitor), `active_window` (`_NET_ACTIVE_WINDOW`), `window_under_cursor` (DFS pelo ponteiro procurando `WM_STATE`, como o C++), `capture_window` (drawable da janela ou retângulo do frame via `_NET_FRAME_EXTENTS` quando `include_decorations`), `capture_window_under_cursor`, `capture_transient_with_parent` (cadeia `WM_TRANSIENT_FOR` + bounding box + sombra suave aproximada + cursor) e `capture_interactive`.
- **Cursor:** `XFixesGetCursorImage` (ARGB premultiplicado) + `blend_cursor_rgba` com hot spot, composição sobre fundo opaco e limites; posição via `QueryPointer`.
- **Pixels:** `x11_data_to_rgba` para ZPixmap depth 24/32 BGRX (little-endian), RGB565 (16bpp) e cinza 8bpp, respeitando `scanline_pad`; saída sempre RGBA8888 com `stride = width*4`, validada por `CapturedImage::validate()`.
- **Sombra:** `add_soft_shadow_rgba` (margem 40, box blur separável raio 10 aplicado 2×, composição da fonte sobre a sombra) — aproximação documentada do `QGraphicsDropShadowEffect` (blur 20, margem 40).
- **6 testes unitários** (monitores, frame extents, BGRX/RGB565/cinza + padding, blend de cursor com hot spot/premultiply/transparência/limites, sombra em imagem 64×64).

### Evidência ao vivo no XWayland local (`fixtures/spikes/xcb-capture-crate.log`)

```text
backend=xcb monitors=1 supported_modes_bits=93 shutters_bits=3
monitor name=Some("HDMI-A-1") x=0 y=0 width=1920 height=1080
modes_match=true shutters_match=true
workspace_error=... X11Error { error_kind: Match, ... request_name: Some("GetImage") }
area64_error=... X11Error { error_kind: Match, ... }
```

**Limitação do ambiente:** `GetImage` na raiz/janelas retorna `BadMatch` sob XWayland (o XWayland não permite ler pixels de janelas X11 pelo root; é por isso que o Spectacle só usa XCB quando a sessão é X11 real — `PlatformLoader.cpp`). Conexão, RandR, monitores, modos e travessia de janelas funcionam; a validação E2E de pixels precisa de sessão X11/Xvfb/Xorg, ausente nesta máquina. O probe termina com código 0 registrando os erros.

## Orquestração de modos e atraso (`spectacle-capture::orchestration`)

Arquivo: `crates/spectacle-capture/src/orchestration.rs` (+ `CaptureFailed` em `CaptureError`).

- `GrabModeSet` (bits 1..64 como ImagePlatform) com construtores `kwin(n)` e `xcb(n)` idênticos a `updateSupportedGrabModes`; `ShutterModes` (`xcb()` = BOTH, `kwin()` = IMMEDIATE).
- `resolve_grab_mode(CaptureMode, GrabModeSet)`: porte de `SpectacleCore::toGrabMode` (WindowUnderCursor → TransientWithParent quando suportado; fallbacks para AllScreens; None sem modos).
- `capture_mode_for_grab` (títulos/notificações; AllScreens vs FullScreen conforme suporte a CurrentScreen).
- `plan_shutter(timeout_ms, immediate_supported, on_click_supported)` e `resolve_capture_timeout`: timeout negativo pede OnClick; KWin sem OnClick cai para `captureDelay`; XCB aceita OnClick.
- `DelayState` (modelo puro da QVariantAnimation): `tick(delta)` retorna `remaining_ms`, `progress`, `hide_windows` (≤ 500 ms) e `finished`; `cancel()` reseta; duração 0 não roda.
- **5 testes novos** (11 no total em `spectacle-capture`): capacidades KWin/XCB, fallbacks de modo, títulos, planos de shutter/timeout, ticks/hide/cancel/finish/overshoot.

## Pendências da F2

1. **X11 E2E real:** validar `GetImage`/captura de pixels em sessão X11 (Xvfb/Xorg) — sob XWayland retorna BadMatch; falta o grab de ponteiro real do `OnClick` (o plano de shutter já existe).
2. **Composição multi-monitor:** `combinedImage`/`subGeometryList` (DPR por tela) e reescalonamento na exportação ainda não portados.
3. **ScreenShot3 E2E:** validar em KWin compatível (o KWin 6.8.4 local não expõe ScreenShot3; o código V3 foi portado do C++ mas ainda não executado ao vivo).
4. **ScreenShot2/3:** regressões visuais/pixels contra o C++ e teste de DPR fracionário; regiões exatas de transients (clipping por região) e sombra fiel ao `QGraphicsDropShadowEffect`.
5. Integração com overlay (F3) e com o ator da aplicação.
