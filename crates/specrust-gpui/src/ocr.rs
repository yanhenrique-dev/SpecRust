//! OCR via CLI do Tesseract (sem C++/Qt) usando o catálogo de idiomas puro de
//! `specrust-ocr`.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use specrust_ocr::{discover_languages, normalize_available_languages, select_initial_languages};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrEngineInfo {
    pub binary: String,
    pub tessdata_dir: Option<PathBuf>,
    pub available: Vec<String>,
}

/// Resultado do parse de `tesseract --list-langs`:
/// `List of available languages in "/usr/share/tessdata/" (3):`.
pub fn parse_list_langs_output(output: &str) -> (Option<PathBuf>, Vec<String>) {
    let mut dir = None;
    let mut languages = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("List of available languages") {
            if let (Some(start), Some(end)) = (rest.find('"'), rest.rfind('"'))
                && end > start + 1
            {
                dir = Some(PathBuf::from(&rest[start + 1..end]));
            }
            continue;
        }
        if line.ends_with(':') {
            continue;
        }
        if !line.contains(char::is_whitespace) && !line.starts_with('[') {
            languages.push(line.to_string());
        }
    }
    (dir, normalize_available_languages(&languages))
}

pub fn detect_engine(tessdata_override: Option<&Path>) -> OcrEngineInfo {
    let binary = "tesseract".to_string();
    let output = Command::new(&binary).arg("--list-langs").output();
    match output {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let parsed = parse_list_langs_output(&stdout);
            let parsed_from_stderr = if parsed.0.is_none() || parsed.1.is_empty() {
                parse_list_langs_output(&stderr)
            } else {
                (None, Vec::new())
            };
            let mut dir = tessdata_override
                .map(Path::to_path_buf)
                .or(parsed.0)
                .or(parsed_from_stderr.0);
            let mut available = if !parsed.1.is_empty() {
                parsed.1
            } else {
                parsed_from_stderr.1
            };
            if available.is_empty() {
                for candidate in tessdata_candidates(dir.as_deref()) {
                    let langs = discover_languages(&candidate);
                    if !langs.is_empty() {
                        dir = Some(candidate);
                        available = langs;
                        break;
                    }
                }
            }
            if dir.is_none() {
                dir = tessdata_candidates(None)
                    .into_iter()
                    .find(|candidate| candidate.is_dir());
            }
            OcrEngineInfo {
                binary,
                tessdata_dir: dir,
                available,
            }
        }
        _ => OcrEngineInfo {
            binary,
            tessdata_dir: tessdata_override.map(Path::to_path_buf),
            available: Vec::new(),
        },
    }
}

fn tessdata_candidates(explicit: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = explicit {
        candidates.push(dir.to_path_buf());
    }
    if let Some(prefix) = std::env::var_os("TESSDATA_PREFIX") {
        let prefix = PathBuf::from(prefix);
        candidates.push(prefix.clone());
        candidates.push(prefix.join("tessdata"));
    }
    candidates.push(PathBuf::from("/usr/share/tessdata"));
    candidates.push(PathBuf::from("/usr/share/tesseract-ocr/5/tessdata"));
    candidates.push(PathBuf::from("/usr/share/tesseract-ocr/4.00/tessdata"));
    candidates
}

pub fn available_languages(tessdata_override: Option<&Path>) -> Vec<String> {
    detect_engine(tessdata_override).available
}

/// Escolhe os idiomas ativos (válidos, únicos, no máximo 4) com fallback para o
/// primeiro idioma disponível, igual ao `OcrWorker` do app Qt.
pub fn resolve_languages(
    configured: &[String],
    available: &[String],
) -> Result<Vec<String>, String> {
    if available.is_empty() {
        return Err("nenhum dado de idioma do Tesseract disponível".to_string());
    }
    let available = normalize_available_languages(available);
    select_initial_languages(configured, &available)
        .map(|selection| selection.active)
        .ok_or_else(|| "nenhum idioma OCR utilizável".to_string())
}

fn temp_png_path() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "specrust-gpui-ocr-{}-{}-{}.png",
        std::process::id(),
        nanos,
        count
    ))
}

fn cleanup_temp(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Executa o Tesseract sobre o PNG informado e devolve o texto reconhecido.
pub fn recognize_png(
    png_path: &Path,
    configured_languages: &[String],
    engine: &OcrEngineInfo,
) -> Result<(String, Vec<String>), String> {
    if engine.available.is_empty() {
        return Err(
            "Tesseract indisponível ou sem idiomas instalados (instale tesseract-ocr e tesseract-data-eng)"
                .to_string(),
        );
    }
    let languages = resolve_languages(configured_languages, &engine.available)?;
    let mut command = Command::new(&engine.binary);
    command
        .arg(png_path)
        .arg("stdout")
        .arg("-l")
        .arg(languages.join("+"))
        .arg("--psm")
        .arg("3");
    if let Some(dir) = &engine.tessdata_dir {
        command.arg("--tessdata-dir").arg(dir);
    }
    let output = command
        .output()
        .map_err(|error| format!("falha ao executar {}: {error}", engine.binary))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("tesseract falhou com status {}", output.status)
        } else {
            format!("tesseract falhou: {stderr}")
        });
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok((text, languages))
}

/// Reconhece texto em uma imagem RGBA em memória (captura atual ou arquivo aberto).
pub fn recognize_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    configured_languages: &[String],
) -> Result<(String, Vec<String>), String> {
    let engine = detect_engine(None);
    if engine.available.is_empty() {
        return Err(
            "Tesseract indisponível ou sem idiomas instalados (instale tesseract-ocr e tesseract-data-eng)"
                .to_string(),
        );
    }
    let bytes = crate::export::encode_image(rgba, width, height, image::ImageFormat::Png)?;
    let temp = temp_png_path();
    std::fs::write(&temp, &bytes).map_err(|error| {
        cleanup_temp(&temp);
        format!("falha ao gravar imagem temporária de OCR: {error}")
    })?;
    let result = recognize_png(&temp, configured_languages, &engine);
    cleanup_temp(&temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_list_langs_output_with_directory_and_codes() {
        let output =
            "List of available languages in \"/usr/share/tessdata/\" (4):\nafr\neng\nosd\nspa\n";
        let (dir, languages) = parse_list_langs_output(output);
        assert_eq!(dir, Some(PathBuf::from("/usr/share/tessdata/")));
        assert_eq!(languages, vec!["afr", "eng", "spa"]);
    }

    #[test]
    fn parses_list_langs_output_without_directory() {
        let (dir, languages) = parse_list_langs_output("eng\ndeu\n");
        assert_eq!(dir, None);
        assert_eq!(languages, vec!["deu", "eng"]);
    }

    #[test]
    fn resolve_languages_skips_invalid_and_falls_back() {
        let available = vec!["eng".to_string(), "spa".to_string(), "osd".to_string()];
        assert_eq!(
            resolve_languages(&["spa".to_string()], &available).unwrap(),
            vec!["spa"]
        );
        assert_eq!(
            resolve_languages(&["xxx".to_string()], &available).unwrap(),
            vec!["eng"]
        );
        assert!(resolve_languages(&[], &[]).is_err());
    }

    #[test]
    fn language_detection_in_container_finds_english() {
        let languages = available_languages(None);
        if languages.is_empty() {
            // Ambiente sem Tesseract: o teste de reconhecimento abaixo é pulado.
            return;
        }
        assert!(languages.iter().any(|code| code == "eng"), "{languages:?}");
    }

    #[test]
    fn recognizes_hello_world_fixture_when_tesseract_available() {
        let engine = detect_engine(None);
        if engine.available.is_empty() {
            return;
        }
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr_hello.png");
        let decoded = image::open(&fixture).expect("fixture OCR").to_rgba8();
        let (width, height) = decoded.dimensions();
        let (text, languages) =
            recognize_rgba(decoded.as_raw(), width, height, &["eng".to_string()])
                .expect("OCR do fixture");
        assert_eq!(languages, vec!["eng"]);
        assert!(
            text.to_uppercase().contains("HELLO WORLD"),
            "texto reconhecido: {text:?}"
        );
    }
}
