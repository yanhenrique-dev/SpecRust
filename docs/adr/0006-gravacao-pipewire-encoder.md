# ADR-0006: Gravação com wayland-client + PipeWire + encoder

- **Status:** Aceita (captura + VP9/WebM provados no spike F0; demais codecs/áudio validados na F5)
- **Data:** 2026-12-24

## Decisão

Usar `zkde_screencast_unstable_v1` (bind na versão 5 para receber `created(node)`, como o Spectacle 6.8.80; KWin local expõe versão 6) via `wayland-client` + `pipewire-rs` para capturar os frames. Para codificação, usar **FFmpeg (bibliotecas; `ffmpeg-sys-next`/`ffmpeg-next` ou FFI direto)** como caminho principal, porque o GStreamer do ambiente não tem os plugins de contêiner/encoder necessários; avaliar GStreamer-rs apenas se os plugins forem empacotados como dependência. Na F5 validar os 4 formatos + áudio; se o bind FFmpeg para FFmpeg 9 não for viável, usar um processo encoder isolado ou GStreamer com plugins completos.

## Justificativa / evidência

- **Spike F0 (PASS):** `spikes/screencast-probe` vinculou `zkde_screencast_unstable_v1` v5, chamou `stream_region(0,0,64,64,1.0,embedded=2)` e recebeu `created node=77`.
- O node foi consumido com `gst-launch-1.0 pipewiresrc path=77 ! videoconvert ! video/x-raw,format=I420 ! videorate ! video/x-raw,framerate=10/1 ! fdsink` e codificado com `ffmpeg -f rawvideo -pix_fmt yuv420p -s 64x64 -r 10 -c:v libvpx-vp9 -crf 35` em WebM. `ffprobe`: VP9, 64×64, 30 frames, 3,0 s, 1223 bytes. Log em `fixtures/spikes/recording-spike.log`.
- **GStreamer local:** tem `x264enc`, `openh264enc`, `webpenc`, `pipewiresrc`, `pipewiresink`, `videoconvert`, `videorate`, `fdsink`, `aac`; faltam `vp9enc/vpxenc`, `gifenc`, `opusenc`, `mp4mux`, `matroskamux`, `webmmux`.
- **FFmpeg local:** CLI e libs de desenvolvimento presentes (libavcodec 63.24, libavformat 63.16, libavutil 61.19, libswscale 10.5, libswresample 7.6; `ffmpeg 2:9.1`), com `libvpx-vp9`, `libx264`, `libwebp_anim`, `gif`, `libopus`, `aac`.
- Não há KPipeWire Rust; o backend fica isolado em `spectacle-record-kwin`.
