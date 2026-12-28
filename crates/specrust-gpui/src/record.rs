//! Gravação de tela em Rust puro: captura contínua via KWin ScreenShot3/XCB e
//! codificação por FFmpeg (VP9/WebM, H264/MP4, GIF, WebP) com áudio opcional
//! do sistema/microfone via PulseAudio/PipeWire (`pactl` + entrada `pulse` do
//! FFmpeg). Sem Qt/KPipeWire C++.
use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::{TimeZone, Utc};
use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use spa::param::format::{MediaSubtype, MediaType};
use spa::param::format_utils;
use spa::param::video::{VideoFormat as SpaVideoFormat, VideoInfoRaw};
use specrust_config::Settings;
use specrust_config::settings::file_url_to_path;
use specrust_domain::{EnglishDateTimeFormatter, RecordingMode, VideoFormat};
use specrust_export::{autosave_filename, ensure_location_exists};
use specrust_record::format_for_output;
use specrust_record_kwin::{
    CursorMode, KWinWindowInfoClient, ScreencastBackend, StreamEvent, StreamRequest,
    WaylandScreencast, WindowInfoError,
};

use crate::annotate;
use crate::capture::FrameGrabber;

pub const DEFAULT_FPS: u32 = 10;

#[derive(Debug, Clone)]
pub struct RecordConfig {
    pub mode: RecordingMode,
    pub output_path: PathBuf,
    /// Região de recorte em pixels da captura (para `RecordingMode::Region`).
    pub crop: Option<(u32, u32, u32, u32)>,
    pub format: VideoFormat,
    pub fps: u32,
    pub include_pointer: bool,
    pub include_decorations: bool,
    pub include_shadow: bool,
    pub record_system_audio: bool,
    pub record_microphone: bool,
}

/// Fonte de áudio PulseAudio/PipeWire para o FFmpeg.
pub fn audio_inputs(record_system: bool, record_microphone: bool) -> Result<Vec<String>, String> {
    let mut inputs = Vec::new();
    if record_system {
        let sink = pactl_query("get-default-sink")?;
        let monitor = if sink.ends_with(".monitor") {
            sink
        } else {
            format!("{sink}.monitor")
        };
        inputs.push(monitor);
    }
    if record_microphone {
        let source = pactl_query("get-default-source")?;
        if !inputs.iter().any(|existing| existing == &source) {
            inputs.push(source);
        }
    }
    Ok(inputs)
}

fn pactl_query(command: &str) -> Result<String, String> {
    let output = Command::new("pactl")
        .arg(command)
        .output()
        .map_err(|error| format!("pactl indisponível para áudio ({command}): {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "pactl {command} falhou: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() {
        Err(format!("pactl {command} retornou vazio"))
    } else {
        Ok(value)
    }
}

fn push_audio_args(args: &mut Vec<String>, audio_count: usize, codec: &str, bitrate: &str) {
    if audio_count == 0 {
        args.extend(["-an".to_string()]);
        return;
    }
    // Encerra a gravação quando o vídeo (stdin) termina, mesmo com fontes de
    // áudio ao vivo (PulseAudio/PipeWire) que não têm fim próprio.
    args.extend(["-shortest".to_string()]);
    if audio_count == 1 {
        args.extend([
            "-map".to_string(),
            "0:v:0".to_string(),
            "-map".to_string(),
            "1:a:0".to_string(),
        ]);
    } else {
        args.extend([
            "-filter_complex".to_string(),
            "[1:a][2:a]amix=inputs=2:duration=longest[a]".to_string(),
            "-map".to_string(),
            "0:v:0".to_string(),
            "-map".to_string(),
            "[a]".to_string(),
        ]);
    }
    args.extend([
        "-c:a".to_string(),
        codec.to_string(),
        "-b:a".to_string(),
        bitrate.to_string(),
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
    ]);
}

/// Argumentos do FFmpeg para ler quadros RGBA crus do stdin e gravá-los no
/// formato desejado, com zero, uma ou duas fontes de áudio PulseAudio.
pub fn build_ffmpeg_args(
    width: u32,
    height: u32,
    fps: u32,
    format: VideoFormat,
    output: &Path,
    audio_sources: &[String],
) -> Vec<String> {
    build_ffmpeg_args_with_pix_fmt(width, height, fps, format, output, audio_sources, "rgba")
}

/// Como [`build_ffmpeg_args`], mas com pixel format de entrada configurável
/// (`rgba` para capturas ScreenShot3/XCB, `bgra`/`bgr0` para PipeWire).
pub fn build_ffmpeg_args_with_pix_fmt(
    width: u32,
    height: u32,
    fps: u32,
    format: VideoFormat,
    output: &Path,
    audio_sources: &[String],
    input_pix_fmt: &str,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-f".to_string(),
        "rawvideo".to_string(),
        "-pix_fmt".to_string(),
        input_pix_fmt.to_string(),
        "-s".to_string(),
        format!("{width}x{height}"),
        "-r".to_string(),
        fps.max(1).to_string(),
        "-i".to_string(),
        "-".to_string(),
    ];
    let audio_supported = matches!(format, VideoFormat::WebmVp9 | VideoFormat::Mp4H264);
    let sources: &[String] = if audio_supported { audio_sources } else { &[] };
    for source in sources {
        args.extend([
            "-f".to_string(),
            "pulse".to_string(),
            "-i".to_string(),
            source.clone(),
        ]);
    }
    match format {
        VideoFormat::WebmVp9 => {
            args.extend([
                "-c:v".to_string(),
                "libvpx-vp9".to_string(),
                "-b:v".to_string(),
                "0".to_string(),
                "-crf".to_string(),
                "32".to_string(),
                "-deadline".to_string(),
                "realtime".to_string(),
                "-cpu-used".to_string(),
                "8".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
            push_audio_args(&mut args, sources.len(), "libopus", "128k");
            args.extend(["-f".to_string(), "webm".to_string()]);
        }
        VideoFormat::Mp4H264 => {
            args.extend([
                "-c:v".to_string(),
                "libx264".to_string(),
                "-preset".to_string(),
                "ultrafast".to_string(),
                "-crf".to_string(),
                "28".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
            push_audio_args(&mut args, sources.len(), "aac", "128k");
            args.extend([
                "-movflags".to_string(),
                "+faststart".to_string(),
                "-f".to_string(),
                "mp4".to_string(),
            ]);
        }
        VideoFormat::Gif => {
            args.extend([
                "-vf".to_string(),
                format!(
                    "fps={},split[a][b];[a]palettegen[p];[b][p]paletteuse",
                    fps.max(1)
                ),
                "-loop".to_string(),
                "0".to_string(),
                "-an".to_string(),
                "-f".to_string(),
                "gif".to_string(),
            ]);
        }
        VideoFormat::WebP => {
            args.extend([
                "-c:v".to_string(),
                "libwebp_anim".to_string(),
                "-loop".to_string(),
                "0".to_string(),
                "-q:v".to_string(),
                "75".to_string(),
                "-an".to_string(),
                "-f".to_string(),
                "webp".to_string(),
            ]);
        }
    }
    args.push(output.to_string_lossy().into_owned());
    args
}

/// Resolve `--output` (URL `file://` ou caminho) ou o autosave nas
/// configurações de vídeo (`videoSaveLocation`/`videoFilenameTemplate`).
pub fn resolve_video_output(
    settings: &Settings,
    explicit: Option<&str>,
) -> Result<(PathBuf, VideoFormat), String> {
    let preferred = settings.video_save.preferred_video_format;
    if let Some(raw) = explicit.map(str::trim).filter(|value| !value.is_empty()) {
        let path = if raw.starts_with("file://") {
            file_url_to_path(raw)
        } else {
            PathBuf::from(raw)
        };
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("falha ao criar diretório do vídeo: {error}"))?;
        }
        let format = format_for_output(preferred, path.to_str()).unwrap_or(preferred);
        return Ok((path, format));
    }
    let base_dir = ensure_location_exists(&settings.video_save.video_save_location)
        .map_err(|error| error.to_string())?;
    let timestamp = Utc
        .timestamp_millis_opt(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0),
        )
        .single();
    let mut list_files = |dir: &Path| -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(|entry| {
                        Some(entry.ok()?.file_name().to_string_lossy().into_owned())
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut exists = |path: &Path| path.exists();
    let path = autosave_filename(
        &base_dir,
        &settings.video_save.video_filename_template,
        timestamp,
        None,
        preferred.extension(),
        &EnglishDateTimeFormatter,
        &mut list_files,
        &mut exists,
    );
    Ok((path, preferred))
}

pub struct RecordingHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<Result<PathBuf, String>>>,
    output_path: PathBuf,
}

impl RecordingHandle {
    pub fn output_path(&self) -> &Path {
        &self.output_path
    }

    /// Sinaliza parada e aguarda o FFmpeg finalizar o arquivo.
    pub fn stop_and_wait(mut self) -> Result<PathBuf, String> {
        self.stop.store(true, Ordering::Relaxed);
        let join = self
            .join
            .take()
            .ok_or_else(|| "gravação já finalizada".to_string())?;
        join.join()
            .map_err(|_| "thread de gravação encerrou inesperadamente".to_string())?
    }
}

fn resize_frame(
    frame: &[u8],
    width: u32,
    height: u32,
    target_w: u32,
    target_h: u32,
) -> Result<Vec<u8>, String> {
    let image = image::RgbaImage::from_raw(width, height, frame.to_vec())
        .ok_or_else(|| "quadro inválido para redimensionamento".to_string())?;
    let resized = image::imageops::resize(
        &image,
        target_w,
        target_h,
        image::imageops::FilterType::Triangle,
    );
    Ok(resized.into_raw())
}

/// Inicia a gravação em uma thread própria. A captura inicial define as
/// dimensões do vídeo; quadros posteriores de tamanho diferente são
/// redimensionados para manter o stream válido.
pub fn start_recording(config: RecordConfig) -> Result<RecordingHandle, String> {
    match config.mode {
        RecordingMode::Screen => {}
        RecordingMode::Region if config.crop.is_some() => {}
        RecordingMode::Region => {
            return Err("gravação de região requer uma área selecionada".to_string());
        }
        RecordingMode::Window => {}
    }
    let fps = config.fps.max(1);
    let audio_supported = matches!(config.format, VideoFormat::WebmVp9 | VideoFormat::Mp4H264);
    let audio_sources = if audio_supported {
        audio_inputs(config.record_system_audio, config.record_microphone)?
    } else {
        Vec::new()
    };
    if config.mode == RecordingMode::Window {
        return start_window_recording(config, audio_sources);
    }
    let mut grabber = FrameGrabber::new(
        config.include_pointer,
        config.include_decorations,
        config.include_shadow,
    )
    .map_err(|error| error.to_string())?;
    let first_frame = grabber
        .grab_workspace()
        .map_err(|error| format!("falha na captura inicial da gravação: {error}"))?;
    let (first_rgba, width, height) = match config.crop {
        Some((x, y, w, h)) => {
            let cropped = annotate::crop_rgba(
                &first_frame.rgba,
                first_frame.width,
                first_frame.height,
                x as f64,
                y as f64,
                w as f64,
                h as f64,
            )
            .ok_or_else(|| "região de gravação inválida".to_string())?;
            (cropped.0, cropped.1, cropped.2)
        }
        None => (first_frame.rgba, first_frame.width, first_frame.height),
    };
    let args = build_ffmpeg_args(
        width,
        height,
        fps,
        config.format,
        &config.output_path,
        &audio_sources,
    );
    let mut child = Command::new("ffmpeg")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("falha ao iniciar ffmpeg: {error}"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "ffmpeg sem stdin".to_string())?;
    stdin
        .write_all(&first_rgba)
        .map_err(|error| format!("falha ao enviar primeiro quadro ao ffmpeg: {error}"))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let output_path = config.output_path.clone();
    let join = thread::spawn(move || -> Result<PathBuf, String> {
        let interval = Duration::from_secs_f64(1.0 / fps as f64);
        let mut next = Instant::now() + interval;
        let mut error_logged = false;
        while !stop_thread.load(Ordering::Relaxed) {
            let now = Instant::now();
            if next > now {
                thread::sleep(next - now);
            }
            next += interval;
            if next < Instant::now() {
                next = Instant::now() + interval;
            }
            if stop_thread.load(Ordering::Relaxed) {
                break;
            }
            match grabber.grab_workspace() {
                Ok(frame) => {
                    let (source_rgba, source_width, source_height) = match config.crop {
                        Some((x, y, w, h)) => match annotate::crop_rgba(
                            &frame.rgba,
                            frame.width,
                            frame.height,
                            x as f64,
                            y as f64,
                            w as f64,
                            h as f64,
                        ) {
                            Some((cropped, cw, ch)) => (cropped, cw, ch),
                            None => continue,
                        },
                        None => (frame.rgba, frame.width, frame.height),
                    };
                    let bytes = if source_width == width && source_height == height {
                        source_rgba
                    } else {
                        resize_frame(&source_rgba, source_width, source_height, width, height)?
                    };
                    if let Err(error) = stdin.write_all(&bytes) {
                        return Err(format!("falha ao escrever quadro no ffmpeg: {error}"));
                    }
                }
                Err(error) => {
                    if !error_logged {
                        eprintln!("record: quadro descartado: {error}");
                        error_logged = true;
                    }
                }
            }
        }
        drop(stdin);
        let output = child
            .wait_with_output()
            .map_err(|error| format!("falha ao finalizar ffmpeg: {error}"))?;
        if output.status.success() {
            Ok(output_path)
        } else {
            Err(format!(
                "ffmpeg falhou ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    });
    Ok(RecordingHandle {
        stop,
        join: Some(join),
        output_path: config.output_path,
    })
}

struct FfmpegSink {
    stdin: Option<ChildStdin>,
    child: Child,
    output_path: PathBuf,
}

impl FfmpegSink {
    fn start(
        width: u32,
        height: u32,
        fps: u32,
        format: VideoFormat,
        output_path: &Path,
        audio_sources: &[String],
        input_pix_fmt: &str,
    ) -> Result<Self, String> {
        let args = build_ffmpeg_args_with_pix_fmt(
            width,
            height,
            fps,
            format,
            output_path,
            audio_sources,
            input_pix_fmt,
        );
        let mut child = Command::new("ffmpeg")
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("falha ao iniciar ffmpeg: {error}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "ffmpeg sem stdin".to_string())?;
        Ok(Self {
            stdin: Some(stdin),
            child,
            output_path: output_path.to_path_buf(),
        })
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        let Some(stdin) = self.stdin.as_mut() else {
            return Err("ffmpeg já finalizado".to_string());
        };
        stdin
            .write_all(bytes)
            .map_err(|error| format!("falha ao escrever quadro no ffmpeg: {error}"))
    }

    fn finish(mut self) -> Result<PathBuf, String> {
        self.stdin.take();
        let output = self
            .child
            .wait_with_output()
            .map_err(|error| format!("falha ao finalizar ffmpeg: {error}"))?;
        if output.status.success() {
            Ok(self.output_path)
        } else {
            Err(format!(
                "ffmpeg falhou ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

struct WindowCaptureState {
    format: VideoInfoRaw,
    width: u32,
    height: u32,
    pix_fmt: Option<&'static str>,
    sink: Option<FfmpegSink>,
    error: Option<String>,
    frames: u64,
    fps: u32,
    video_format: VideoFormat,
    output_path: PathBuf,
    audio_sources: Vec<String>,
    stop: Arc<AtomicBool>,
    last_written: Option<Instant>,
    frame_interval: Duration,
}

fn wait_for_stream_node(
    screencast: &mut WaylandScreencast,
    stream_id: u32,
    timeout: Duration,
) -> Result<u32, String> {
    let start = Instant::now();
    loop {
        match screencast.poll_events() {
            Ok(events) => {
                for event in events {
                    match event {
                        StreamEvent::Created {
                            stream, node_id, ..
                        } if stream == stream_id => return Ok(node_id),
                        StreamEvent::Failed { stream, error } if stream == stream_id => {
                            return Err(format!("screencast falhou: {error}"));
                        }
                        StreamEvent::Closed { stream } if stream == stream_id => {
                            return Err("stream de janela fechado antes do início".to_string());
                        }
                        _ => {}
                    }
                }
            }
            Err(error) => return Err(format!("erro Wayland no screencast: {error}")),
        }
        if start.elapsed() >= timeout {
            return Err("tempo esgotado aguardando o stream PipeWire da janela".to_string());
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn start_window_recording(
    config: RecordConfig,
    audio_sources: Vec<String>,
) -> Result<RecordingHandle, String> {
    let client = KWinWindowInfoClient::connect()
        .map_err(|error| format!("KWin queryWindowInfo indisponível: {error}"))?;
    let info = client.query_window_info().map_err(|error| match error {
        WindowInfoError::Cancelled => "seleção de janela cancelada".to_string(),
        other => format!("queryWindowInfo falhou: {other}"),
    })?;
    let uuid = info.uuid_value().to_string();
    if uuid.is_empty() {
        return Err("KWin não retornou uuid da janela selecionada".to_string());
    }
    let mut screencast = WaylandScreencast::connect()
        .map_err(|error| format!("screencast Wayland indisponível: {error}"))?;
    let cursor = CursorMode::from_include_pointer(config.include_pointer);
    let stream_id = screencast
        .request_stream(StreamRequest::Window { uuid, cursor })
        .map_err(|error| format!("falha ao criar stream da janela: {error}"))?;
    let node_id = wait_for_stream_node(&mut screencast, stream_id, Duration::from_secs(8))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let output_path = config.output_path.clone();
    let join = thread::spawn(move || -> Result<PathBuf, String> {
        record_window_pipewire(config, audio_sources, screencast, node_id, stop_thread)
    });
    Ok(RecordingHandle {
        stop,
        join: Some(join),
        output_path,
    })
}

fn record_window_pipewire(
    config: RecordConfig,
    audio_sources: Vec<String>,
    screencast: WaylandScreencast,
    node_id: u32,
    stop: Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None)
        .map_err(|error| format!("falha ao criar mainloop PipeWire: {error}"))?;
    let context = pw::context::ContextRc::new(&mainloop, None)
        .map_err(|error| format!("falha ao criar contexto PipeWire: {error}"))?;
    let core = context
        .connect_rc(None)
        .map_err(|error| format!("falha ao conectar no PipeWire: {error}"))?;
    let props = properties! {
        *pw::keys::MEDIA_TYPE => "Video",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "ScreenCapture",
        *pw::keys::NODE_NAME => "specrust-gpui-window",
    };
    let stream = pw::stream::StreamRc::new(core, "specrust-window-capture", props)
        .map_err(|error| format!("falha ao criar stream PipeWire: {error}"))?;
    let fps = config.fps.max(1);
    let state = Rc::new(RefCell::new(WindowCaptureState {
        format: VideoInfoRaw::new(),
        width: 0,
        height: 0,
        pix_fmt: None,
        sink: None,
        error: None,
        frames: 0,
        fps,
        video_format: config.format,
        output_path: config.output_path.clone(),
        audio_sources,
        stop: stop.clone(),
        last_written: None,
        frame_interval: Duration::from_secs_f64(1.0 / fps as f64),
    }));
    let listener_state = state.clone();
    let _listener = stream
        .add_local_listener_with_user_data(listener_state)
        .param_changed(|_, state, id, param| {
            let Some(param) = param else {
                return;
            };
            if id != spa::param::ParamType::Format.as_raw() {
                return;
            }
            let Ok((media_type, media_subtype)) = format_utils::parse_format(param) else {
                return;
            };
            if media_type != MediaType::Video || media_subtype != MediaSubtype::Raw {
                return;
            }
            let mut state = state.borrow_mut();
            if let Err(error) = state.format.parse(param) {
                state.error = Some(format!("formato PipeWire inválido: {error:?}"));
                state.stop.store(true, Ordering::Relaxed);
                return;
            }
            let size = state.format.size();
            state.width = size.width;
            state.height = size.height;
            state.pix_fmt = match state.format.format() {
                SpaVideoFormat::BGRA => Some("bgra"),
                SpaVideoFormat::BGRx => Some("bgr0"),
                other => {
                    state.error = Some(format!("formato PipeWire não suportado: {other:?}"));
                    state.stop.store(true, Ordering::Relaxed);
                    None
                }
            };
        })
        .process(|stream, state| {
            let mut state = state.borrow_mut();
            if state.error.is_some() || state.stop.load(Ordering::Relaxed) {
                return;
            }
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            if state.width == 0 || state.height == 0 {
                return;
            }
            let Some(pix_fmt) = state.pix_fmt else {
                return;
            };
            let now = Instant::now();
            if let Some(last) = state.last_written
                && now.duration_since(last) < state.frame_interval
            {
                return;
            }
            if state.sink.is_none() {
                match FfmpegSink::start(
                    state.width,
                    state.height,
                    state.fps,
                    state.video_format,
                    &state.output_path,
                    &state.audio_sources,
                    pix_fmt,
                ) {
                    Ok(sink) => state.sink = Some(sink),
                    Err(error) => {
                        state.error = Some(error);
                        state.stop.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            }
            let (width, height) = (state.width as usize, state.height as usize);
            let datas = buffer.datas_mut();
            if datas.is_empty() {
                return;
            }
            let data = &mut datas[0];
            let (offset, size, stride) = {
                let chunk = data.chunk();
                (
                    chunk.offset() as usize,
                    chunk.size() as usize,
                    chunk.stride(),
                )
            };
            let Some(raw) = data.data() else {
                return;
            };
            let row_bytes = width * 4;
            let frame_bytes = row_bytes * height;
            let stride_abs = stride.unsigned_abs() as usize;
            let frame = if stride_abs == row_bytes
                && offset + frame_bytes <= raw.len()
                && size >= frame_bytes
            {
                raw[offset..offset + frame_bytes].to_vec()
            } else if stride > 0
                && stride_abs >= row_bytes
                && offset + stride_abs * height <= raw.len()
            {
                let mut packed = Vec::with_capacity(frame_bytes);
                for row in 0..height {
                    let start = offset + row * stride_abs;
                    packed.extend_from_slice(&raw[start..start + row_bytes]);
                }
                packed
            } else if offset + frame_bytes <= raw.len() {
                raw[offset..offset + frame_bytes].to_vec()
            } else {
                return;
            };
            let result = state.sink.as_mut().expect("sink iniciado").write(&frame);
            if let Err(error) = result {
                state.error = Some(error);
                state.stop.store(true, Ordering::Relaxed);
                return;
            }
            state.last_written = Some(now);
            state.frames += 1;
        })
        .register()
        .map_err(|error| format!("falha ao registrar listener PipeWire: {error}"))?;

    let obj = spa::pod::object!(
        spa::utils::SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaType,
            Id,
            MediaType::Video
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaSubtype,
            Id,
            MediaSubtype::Raw
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            SpaVideoFormat::BGRA,
            SpaVideoFormat::BGRA,
            SpaVideoFormat::BGRx
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            spa::utils::Rectangle {
                width: 480,
                height: 300
            },
            spa::utils::Rectangle {
                width: 1,
                height: 1
            },
            spa::utils::Rectangle {
                width: 8192,
                height: 8192
            }
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            spa::utils::Fraction { num: 30, denom: 1 },
            spa::utils::Fraction { num: 0, denom: 1 },
            spa::utils::Fraction { num: 240, denom: 1 }
        ),
    );
    let values: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(obj),
    )
    .map_err(|error| format!("falha ao serializar formato PipeWire: {error:?}"))?
    .0
    .into_inner();
    let mut params = [spa::pod::Pod::from_bytes(&values)
        .ok_or_else(|| "pod de formato PipeWire inválido".to_string())?];
    stream
        .connect(
            spa::utils::Direction::Input,
            Some(node_id),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|error| format!("falha ao conectar stream PipeWire ao node {node_id}: {error}"))?;

    let mainloop_timer = mainloop.clone();
    let stop_timer = stop.clone();
    let timer = mainloop.loop_().add_timer(move |_| {
        if stop_timer.load(Ordering::Relaxed) {
            mainloop_timer.quit();
        }
    });
    timer
        .update_timer(
            Some(Duration::from_millis(50)),
            Some(Duration::from_millis(50)),
        )
        .into_result()
        .map_err(|error| format!("falha ao armar timer PipeWire: {error}"))?;
    mainloop.run();

    let (sink, error) = {
        let mut state = state.borrow_mut();
        (state.sink.take(), state.error.take())
    };
    let finished = sink.map(FfmpegSink::finish);
    drop(screencast);
    if let Some(error) = error {
        return Err(error);
    }
    match finished {
        Some(Ok(path)) => Ok(path),
        Some(Err(error)) => Err(error),
        None => Err("nenhum quadro capturado da janela".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_args_webm_vp9_opus_with_one_audio_source() {
        let args = build_ffmpeg_args(
            960,
            300,
            10,
            VideoFormat::WebmVp9,
            Path::new("/tmp/out.webm"),
            &["specrust_sink.monitor".to_string()],
        );
        let joined = args.join(" ");
        assert!(joined.contains("-f rawvideo -pix_fmt rgba -s 960x300 -r 10 -i -"));
        assert!(joined.contains("-f pulse -i specrust_sink.monitor"));
        assert!(joined.contains("-c:v libvpx-vp9"));
        assert!(joined.contains("-map 0:v:0 -map 1:a:0"));
        assert!(joined.contains("-c:a libopus -b:a 128k -ar 48000 -ac 2"));
        assert!(joined.ends_with("-f webm /tmp/out.webm"));
    }

    #[test]
    fn ffmpeg_args_accept_pipewire_bgra_input() {
        let args = build_ffmpeg_args_with_pix_fmt(
            480,
            300,
            10,
            VideoFormat::WebmVp9,
            Path::new("/tmp/out.webm"),
            &["specrust_sink.monitor".to_string()],
            "bgra",
        )
        .join(" ");
        assert!(args.contains("-f rawvideo -pix_fmt bgra -s 480x300 -r 10 -i -"));
        assert!(args.contains("-c:v libvpx-vp9"));
    }

    #[test]
    fn ffmpeg_args_mp4_mixes_two_audio_sources() {
        let args = build_ffmpeg_args(
            320,
            200,
            15,
            VideoFormat::Mp4H264,
            Path::new("/tmp/out.mp4"),
            &["sink.monitor".to_string(), "mic".to_string()],
        );
        let joined = args.join(" ");
        assert!(joined.contains("-filter_complex [1:a][2:a]amix=inputs=2:duration=longest[a]"));
        assert!(joined.contains("-map [a]"));
        assert!(joined.contains("-c:a aac -b:a 128k"));
        assert!(joined.contains("-c:v libx264 -preset ultrafast"));
    }

    #[test]
    fn ffmpeg_args_gif_and_webp_disable_audio() {
        let gif = build_ffmpeg_args(
            64,
            64,
            10,
            VideoFormat::Gif,
            Path::new("/tmp/out.gif"),
            &["sink.monitor".to_string()],
        )
        .join(" ");
        assert!(!gif.contains("-f pulse"));
        assert!(gif.contains("palettegen"));
        assert!(gif.contains("-an -f gif"));
        let webp = build_ffmpeg_args(
            64,
            64,
            10,
            VideoFormat::WebP,
            Path::new("/tmp/out.webp"),
            &[],
        )
        .join(" ");
        assert!(webp.contains("-c:v libwebp_anim"));
        assert!(webp.contains("-an -f webp"));
    }

    #[test]
    fn resolve_video_output_uses_explicit_extension_format() {
        let dir = std::env::temp_dir().join(format!("specrust-record-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = Settings::defaults(&specrust_config::DefaultLocations::new(&dir, &dir));
        let explicit = dir.join("clip.mp4");
        let (path, format) =
            resolve_video_output(&settings, explicit.to_str()).expect("resolve output");
        assert_eq!(path, explicit);
        assert_eq!(format, VideoFormat::Mp4H264);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
