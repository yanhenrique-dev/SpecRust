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

## Pendências da F2

1. **Backend XCB** (`spectacle-capture-xcb` com `x11rb`): todos os modos, cursor XFixes, sombra, on-click, multi-tela.
2. **Orquestração de captura** (`spectacle-capture`): `toGrabMode` (fallback de modos), atraso/countdown/cancelamento, `OnClick` (XCB) vs imediato (KWin), combinação multi-monitor com `subGeometryList` e reescalonamento.
3. **ScreenShot3 E2E:** validar em KWin compatível (o KWin 6.8.4 local não expõe ScreenShot3; o código V3 foi portado do C++ mas ainda não executado ao vivo).
4. **Fixtures visuais/pixels:** comparação com capturas do C++ e testes de DPR fracionário.
5. Integração com overlay (F3) e com o ator da aplicação.
