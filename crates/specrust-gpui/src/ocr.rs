//! OCR via CLI do Tesseract (sem C++/Qt) usando o catálogo de idiomas puro de
//! `specrust-ocr`.
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use specrust_ocr::{discover_languages, normalize_available_languages, select_initial_languages};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const STALE_PNG_TTL: Duration = Duration::from_secs(3600);
const STALE_TEXT_TTL: Duration = Duration::from_secs(3600);
const MAX_KEPT_TEXT_FILES: usize = 3;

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

fn current_effective_uid() -> Result<u32, String> {
    let status = fs::read_to_string("/proc/self/status")
        .map_err(|error| format!("falha ao ler /proc/self/status: {error}"))?;
    let line = status
        .lines()
        .find(|line| line.starts_with("Uid:"))
        .ok_or_else(|| "campo Uid ausente em /proc/self/status".to_string())?;
    let mut fields = line.trim_start_matches("Uid:").split_whitespace();
    let _real = fields.next();
    fields
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| "uid efetivo malformado em /proc/self/status".to_string())
}

fn runtime_base_dir(subdir: &str, legacy_prefix: &str) -> Result<PathBuf, String> {
    let uid = current_effective_uid()?;
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        let runtime = PathBuf::from(runtime);
        if runtime.is_absolute() {
            return Ok(runtime.join("specrust").join(subdir));
        }
    }
    Ok(std::env::temp_dir().join(format!("{legacy_prefix}-{uid}")))
}

pub fn ocr_png_dir() -> Result<PathBuf, String> {
    runtime_base_dir("ocr", "specrust-ocr")
}

pub fn ocr_text_dir() -> Result<PathBuf, String> {
    runtime_base_dir("ocr-text", "specrust-ocr-text")
}

/// Garante diretório privado `0700` do uid atual sem seguir symlinks em
/// nenhum componente do caminho.
pub fn ensure_private_dir(base: &Path) -> Result<PathBuf, String> {
    if !base.is_absolute() {
        return Err("diretório privado de OCR deve ser absoluto".to_string());
    }
    let uid = current_effective_uid()?;
    let mut current = PathBuf::new();
    for component in base.components() {
        current.push(component.as_os_str());
        let meta = fs::symlink_metadata(&current);
        match meta {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!(
                    "symlink não permitido no caminho: {}",
                    current.display()
                ));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(format!("componente não é diretório: {}", current.display()));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                DirBuilder::new()
                    .mode(0o700)
                    .create(&current)
                    .map_err(|error| format!("falha a criar {}: {error}", current.display()))?;
            }
            Err(error) => {
                return Err(format!(
                    "falha ao inspecionar {}: {error}",
                    current.display()
                ));
            }
        }
    }
    let meta = fs::symlink_metadata(base)
        .map_err(|error| format!("falha ao inspecionar diretório privado: {error}"))?;
    if meta.uid() != uid || meta.mode() & 0o777 != 0o700 {
        return Err(format!(
            "diretório privado de OCR inválido (modo/uid): {}",
            base.display()
        ));
    }
    Ok(base.to_path_buf())
}

fn create_private_file(
    dir: &Path,
    prefix: &str,
    extension: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    for attempt in 0..64usize {
        let path = dir.join(format!(
            "{prefix}-{pid}-{nanos}-{count}-{attempt}.{extension}"
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
                    let _ = fs::remove_file(&path);
                    return Err(format!("falha ao gravar arquivo privado de OCR: {error}"));
                }
                drop(file);
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("falha ao criar arquivo privado de OCR: {error}")),
        }
    }
    Err("não foi possível criar arquivo privado de OCR único".to_string())
}

fn prune_stale(dir: &Path, prefix: &str, extension: &str, ttl: Duration, keep_newest: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !name.starts_with(prefix) || !name.ends_with(&format!(".{extension}")) {
            continue;
        }
        let modified = meta.modified().unwrap_or(now);
        if now.duration_since(modified).unwrap_or_default() > ttl {
            let _ = fs::remove_file(&path);
        } else {
            candidates.push((modified, path));
        }
    }
    candidates.sort_by(|(left_time, left_path), (right_time, right_path)| {
        left_time
            .cmp(right_time)
            .then_with(|| left_path.cmp(right_path))
    });
    let excess = candidates.len().saturating_sub(keep_newest);
    for (_, path) in candidates.into_iter().take(excess) {
        let _ = fs::remove_file(path);
    }
}

/// Guarda RAII do PNG privado usado pelo Tesseract: removido em qualquer saída.
pub struct PrivateOcrPng {
    path: PathBuf,
}

impl PrivateOcrPng {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PrivateOcrPng {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Cria PNG `0600` com `create_new` em diretório `0700`, sem seguir symlinks,
/// e remove arquivos antigos do mesmo diretório.
pub fn create_private_png(base: &Path, bytes: &[u8]) -> Result<PrivateOcrPng, String> {
    let dir = ensure_private_dir(base)?;
    prune_stale(&dir, "ocr-", "png", STALE_PNG_TTL, 0);
    let path = create_private_file(&dir, "ocr", "png", bytes)?;
    Ok(PrivateOcrPng { path })
}

/// Grava o texto reconhecido em arquivo privado `0600` e rotaciona arquivos
/// anteriores, evitando retenção indefinida em `/tmp` público.
pub fn write_private_ocr_text(base: &Path, text: &str) -> Result<PathBuf, String> {
    let dir = ensure_private_dir(base)?;
    let path = create_private_file(&dir, "specrust-ocr", "txt", text.as_bytes())?;
    prune_stale(
        &dir,
        "specrust-ocr-",
        "txt",
        STALE_TEXT_TTL,
        MAX_KEPT_TEXT_FILES,
    );
    Ok(path)
}

/// Abre o arquivo de texto com o opener informado e colhe o filho em thread
/// separada (sem bloquear a UI, sem zumbi). `path_env` permite isolar o PATH
/// em testes sem mutar variáveis globais.
pub fn spawn_ocr_opener_with_env(
    path: &Path,
    opener: &str,
    path_env: Option<&Path>,
) -> Result<std::thread::JoinHandle<()>, String> {
    let mut command = Command::new(opener);
    command
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(path_env) = path_env {
        command.env("PATH", path_env);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("falha ao abrir editor de OCR ({opener}): {error}"))?;
    Ok(std::thread::spawn(move || {
        let _ = child.wait();
    }))
}

pub fn spawn_ocr_opener(path: &Path, opener: &str) -> Result<std::thread::JoinHandle<()>, String> {
    spawn_ocr_opener_with_env(path, opener, None)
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
    let dir = ocr_png_dir()?;
    let temp = create_private_png(&dir, &bytes)?;
    recognize_png(temp.path(), configured_languages, &engine)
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

    fn private_test_base(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "specrust-ocr-test-{}-{}-{}",
            tag,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn private_png_is_0600_in_0700_dir_and_never_follows_symlink() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let base = private_test_base("png");
        let dir = base.join("ocr");
        // symlink no diretório base é rejeitado antes de qualquer escrita.
        let sentinel = base.join("sentinel");
        fs::create_dir_all(&base).unwrap();
        fs::write(&sentinel, b"intacto").unwrap();
        symlink(&sentinel, base.join("ocr-link")).unwrap();
        assert!(ensure_private_dir(&base.join("ocr-link")).is_err());
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "intacto");

        let guard = create_private_png(&dir, b"conteudo-de-captura").unwrap();
        let path = guard.path().to_path_buf();
        assert_eq!(
            fs::symlink_metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read(&path).unwrap(), b"conteudo-de-captura");

        // Symlink pré-existente com nome previsível não é seguido nem truncado.
        symlink(&sentinel, dir.join("ocr-0-0-0-0.png")).unwrap();
        let second = create_private_png(&dir, b"nova-captura").unwrap();
        assert_ne!(second.path(), Path::new(&dir.join("ocr-0-0-0-0.png")));
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "intacto");
        drop(guard);
        drop(second);
        assert!(!path.exists());
        assert!(fs::symlink_metadata(sentinel).is_ok());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn private_ocr_text_rotates_and_opener_is_reaped() {
        use std::os::unix::fs::PermissionsExt;

        let base = private_test_base("text");
        let dir = base.join("ocr-text");
        let opener_dir = base.join("bin");
        let marker = base.join("opened.txt");
        fs::create_dir_all(&opener_dir).unwrap();
        let fake = opener_dir.join("specrust-fake-opener");
        fs::write(
            &fake,
            format!("#!/bin/sh\nprintf '%s' \"$1\" > \"{}\"\n", marker.display()),
        )
        .unwrap();
        let mut perms = fs::metadata(&fake).unwrap().permissions();
        perms.set_mode(0o700);
        fs::set_permissions(&fake, perms).unwrap();

        let mut paths = Vec::new();
        for index in 0..5 {
            paths.push(write_private_ocr_text(&dir, &format!("texto-{index}")).unwrap());
        }
        assert_eq!(
            fs::symlink_metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::symlink_metadata(&paths[4])
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let remaining: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .collect();
        assert_eq!(remaining.len(), MAX_KEPT_TEXT_FILES);
        assert!(remaining.contains(&paths[4]));

        let reaper =
            spawn_ocr_opener_with_env(&paths[4], "specrust-fake-opener", Some(&opener_dir))
                .unwrap();
        reaper.join().unwrap();
        assert_eq!(
            fs::read_to_string(&marker).unwrap(),
            paths[4].to_string_lossy()
        );
        let _ = fs::remove_dir_all(&base);
    }
}
