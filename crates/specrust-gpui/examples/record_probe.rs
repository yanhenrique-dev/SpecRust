//! Probe E2E da gravação do app GPUI (captura contínua + FFmpeg + áudio
//! PulseAudio/PipeWire). Uso:
//! record_probe --seconds 2 --output /tmp/out.webm [--format webm|mp4|gif|webp]
//!              [--system-audio] [--microphone] [--fps 10]
use std::process::ExitCode;
use std::time::Duration;

use specrust_domain::{RecordingMode, VideoFormat};
use specrust_gpui::config as app_config;
use specrust_gpui::record::{DEFAULT_FPS, RecordConfig, resolve_video_output, start_recording};

fn format_from_name(name: &str) -> Option<VideoFormat> {
    match name
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "webm" | "vp9" => Some(VideoFormat::WebmVp9),
        "mp4" | "h264" => Some(VideoFormat::Mp4H264),
        "gif" => Some(VideoFormat::Gif),
        "webp" => Some(VideoFormat::WebP),
        _ => None,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut seconds = 2.0_f64;
    let mut output: Option<String> = None;
    let mut format_name: Option<String> = None;
    let mut system_audio = false;
    let mut microphone = false;
    let mut fps = DEFAULT_FPS;
    let mut region: Option<(u32, u32, u32, u32)> = None;
    let mut mode_name: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seconds" => {
                i += 1;
                seconds = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(2.0);
            }
            "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "--format" => {
                i += 1;
                format_name = args.get(i).cloned();
            }
            "--fps" => {
                i += 1;
                fps = args
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(DEFAULT_FPS);
            }
            "--mode" => {
                i += 1;
                mode_name = args.get(i).cloned();
            }
            "--region" => {
                i += 1;
                let raw = args.get(i).cloned().unwrap_or_default();
                let parts: Vec<u32> = raw
                    .split(',')
                    .filter_map(|value| value.trim().parse().ok())
                    .collect();
                if parts.len() != 4 || parts[2] == 0 || parts[3] == 0 {
                    eprintln!("RECORD_GPUI_RESULT ok=false error=região inválida {raw}");
                    return ExitCode::from(2);
                }
                region = Some((parts[0], parts[1], parts[2], parts[3]));
            }
            "--system-audio" => system_audio = true,
            "--microphone" => microphone = true,
            other => {
                eprintln!("RECORD_GPUI_RESULT ok=false error=argumento desconhecido {other}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let settings = app_config::load_settings();
    let (output_path, mut format) = match resolve_video_output(&settings, output.as_deref()) {
        Ok(resolved) => resolved,
        Err(error) => {
            eprintln!("RECORD_GPUI_RESULT ok=false error={error}");
            return ExitCode::from(1);
        }
    };
    if let Some(name) = format_name.as_deref() {
        match format_from_name(name) {
            Some(parsed) => format = parsed,
            None => {
                eprintln!("RECORD_GPUI_RESULT ok=false error=formato inválido {name}");
                return ExitCode::from(2);
            }
        }
    }
    let mode = match mode_name.as_deref() {
        Some("screen") => RecordingMode::Screen,
        Some("region") => RecordingMode::Region,
        Some("window") => RecordingMode::Window,
        Some(other) => {
            eprintln!("RECORD_GPUI_RESULT ok=false error=modo inválido {other}");
            return ExitCode::from(2);
        }
        None if region.is_some() => RecordingMode::Region,
        None => RecordingMode::Screen,
    };
    let config = RecordConfig {
        mode,
        output_path: output_path.clone(),
        crop: region,
        format,
        fps,
        include_pointer: settings.gui.video_include_pointer,
        include_decorations: true,
        include_shadow: true,
        record_system_audio: system_audio,
        record_microphone: microphone,
    };
    let handle = match start_recording(config) {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("RECORD_GPUI_RESULT ok=false error={error}");
            return ExitCode::from(1);
        }
    };
    eprintln!(
        "RECORD_GPUI_EVENT started path={} format={:?} fps={} system_audio={} microphone={}",
        output_path.display(),
        format,
        fps,
        system_audio,
        microphone
    );
    std::thread::sleep(Duration::from_secs_f64(seconds.max(0.2)));
    match handle.stop_and_wait() {
        Ok(path) => {
            let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
            println!(
                "RECORD_GPUI_RESULT ok=true path={} format={:?} bytes={} fps={} system_audio={} microphone={}",
                path.display(),
                format,
                bytes,
                fps,
                system_audio,
                microphone
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("RECORD_GPUI_RESULT ok=false error={error}");
            ExitCode::from(1)
        }
    }
}
