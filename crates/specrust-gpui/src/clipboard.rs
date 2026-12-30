//! Área de transferência em Rust puro via `arboard` (X11 e Wayland
//! data-control), sem `wl-copy`/`xclip` externos.
//!
//! No Linux a seleção pertence ao processo que a criou: se ele sai, o conteúdo
//! morre (Wayland) ou depende de um clipboard manager (X11). Por isso:
//! - no modo GUI um único `ClipboardOwner` permanece vivo no estado do app e é
//!   reutilizado em todas as cópias;
//! - em fluxos que terminam logo (background/CLI/quit-after-copy/OCR), antes de
//!   sair um helper desanexado `--clipboard-serve` assume a seleção com
//!   `SetExtLinux::wait()`, servindo requests até outra cópia substituí-la.

use std::borrow::Cow;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arboard::{Clipboard, ImageData, SetExtLinux};

pub const CLIPBOARD_SERVE_FLAG: &str = "--clipboard-serve";
const PAYLOAD_MAGIC: &[u8] = b"SPECRUST-CLIPBOARD-V1\n";
const MAX_PAYLOAD_BYTES: usize = 256 * 1024 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);
const READY_LINE: &str = "READY\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardPayload {
    Text(String),
    Image {
        rgba: Vec<u8>,
        width: u32,
        height: u32,
    },
}

impl ClipboardPayload {
    fn encode(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::from(PAYLOAD_MAGIC);
        match self {
            Self::Text(text) => {
                let bytes = text.as_bytes();
                let len = u64::try_from(bytes.len())
                    .map_err(|_| "texto grande demais para a área de transferência".to_string())?;
                out.push(b'T');
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(bytes);
            }
            Self::Image {
                rgba,
                width,
                height,
            } => {
                validate_image(rgba, *width, *height)?;
                let len = u64::try_from(rgba.len())
                    .map_err(|_| "imagem grande demais para a área de transferência".to_string())?;
                out.push(b'I');
                out.extend_from_slice(&width.to_le_bytes());
                out.extend_from_slice(&height.to_le_bytes());
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(rgba);
            }
        }
        Ok(out)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let rest = bytes
            .strip_prefix(PAYLOAD_MAGIC)
            .ok_or_else(|| "arquivo temporário do helper inválido".to_string())?;
        let (kind, mut rest) = rest
            .split_first()
            .ok_or_else(|| "arquivo temporário do helper truncado".to_string())?;
        const U64_LEN: usize = std::mem::size_of::<u64>();
        const U32_LEN: usize = std::mem::size_of::<u32>();
        match kind {
            b'T' => {
                if rest.len() < U64_LEN {
                    return Err("arquivo temporário do helper truncado".to_string());
                }
                let len = u64::from_le_bytes(rest[..U64_LEN].try_into().unwrap()) as usize;
                rest = &rest[U64_LEN..];
                if rest.len() != len {
                    return Err("arquivo temporário do helper corrompido".to_string());
                }
                let text = String::from_utf8(rest.to_vec())
                    .map_err(|_| "texto do helper inválido".to_string())?;
                Ok(Self::Text(text))
            }
            b'I' => {
                if rest.len() < U32_LEN * 2 + U64_LEN {
                    return Err("arquivo temporário do helper truncado".to_string());
                }
                let width = u32::from_le_bytes(rest[..U32_LEN].try_into().unwrap());
                rest = &rest[U32_LEN..];
                let height = u32::from_le_bytes(rest[..U32_LEN].try_into().unwrap());
                rest = &rest[U32_LEN..];
                let len = u64::from_le_bytes(rest[..U64_LEN].try_into().unwrap()) as usize;
                rest = &rest[U64_LEN..];
                if rest.len() != len {
                    return Err("arquivo temporário do helper corrompido".to_string());
                }
                let rgba = rest.to_vec();
                validate_image(&rgba, width, height)?;
                Ok(Self::Image {
                    rgba,
                    width,
                    height,
                })
            }
            _ => Err("tipo de conteúdo do helper desconhecido".to_string()),
        }
    }
}

fn validate_image(rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "dimensões inválidas da imagem".to_string())?;
    if width == 0 || height == 0 || rgba.len() < expected {
        return Err("dimensões inválidas da imagem".to_string());
    }
    Ok(())
}

/// Abstração do backend de clipboard para testes sem sessão gráfica.
pub trait ClipboardBackend: Send {
    fn set_text(&mut self, text: &str) -> Result<(), String>;
    fn set_image(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), String>;
}

pub struct ArboardBackend {
    clipboard: Clipboard,
}

impl ClipboardBackend for ArboardBackend {
    fn set_text(&mut self, text: &str) -> Result<(), String> {
        self.clipboard
            .set_text(text.to_owned())
            .map_err(|error| error.to_string())
    }

    fn set_image(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
        let image = ImageData {
            width: width as usize,
            height: height as usize,
            bytes: Cow::Borrowed(rgba),
        };
        self.clipboard
            .set_image(image)
            .map_err(|error| error.to_string())
    }
}

/// Dono persistente da seleção: uma única instância é criada sob demanda e
/// reutilizada por todas as cópias do processo, evitando o drop prematuro.
pub struct ClipboardOwner<B: ClipboardBackend = ArboardBackend> {
    backend: Option<B>,
    last_payload: Option<ClipboardPayload>,
    make_backend: fn() -> Result<B, String>,
}

impl ClipboardOwner<ArboardBackend> {
    pub fn new() -> Self {
        Self::with_factory(|| {
            Clipboard::new()
                .map(|clipboard| ArboardBackend { clipboard })
                .map_err(|error| error.to_string())
        })
    }
}

impl Default for ClipboardOwner<ArboardBackend> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: ClipboardBackend> ClipboardOwner<B> {
    pub fn with_factory(make_backend: fn() -> Result<B, String>) -> Self {
        Self {
            backend: None,
            last_payload: None,
            make_backend,
        }
    }

    pub fn has_backend(&self) -> bool {
        self.backend.is_some()
    }

    pub fn last_payload(&self) -> Option<&ClipboardPayload> {
        self.last_payload.as_ref()
    }

    pub fn copy_text(&mut self, text: &str) -> Result<(), String> {
        self.ensure_backend()?;
        let backend = self.backend.as_mut().expect("backend inicializado");
        backend.set_text(text)?;
        self.last_payload = Some(ClipboardPayload::Text(text.to_owned()));
        Ok(())
    }

    pub fn copy_image(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
        validate_image(rgba, width, height)?;
        self.ensure_backend()?;
        let backend = self.backend.as_mut().expect("backend inicializado");
        backend.set_image(rgba, width, height)?;
        self.last_payload = Some(ClipboardPayload::Image {
            rgba: rgba.to_vec(),
            width,
            height,
        });
        Ok(())
    }

    /// Transfere a posse para o helper desanexado e libera o backend local
    /// (no X11 o drop aciona o handover ao clipboard manager).
    pub fn prepare_quit(&mut self) -> Result<(), String> {
        let handoff = match self.last_payload.clone() {
            Some(payload) => spawn_clipboard_helper(&payload).map(|_| ()),
            None => Ok(()),
        };
        self.backend = None;
        handoff
    }

    fn ensure_backend(&mut self) -> Result<(), String> {
        if self.backend.is_none() {
            self.backend = Some((self.make_backend)()?);
        }
        Ok(())
    }
}

/// Arquivo temporário privado (diretório 0700, arquivo 0600) para passar o
/// conteúdo ao helper sem expor dados a outros usuários nem usar shell.
pub struct PrivatePayload {
    file: PathBuf,
    armed: bool,
}

impl PrivatePayload {
    pub fn create(payload: &ClipboardPayload, base: &Path) -> Result<Self, String> {
        if !base.is_absolute() {
            return Err("diretório temporário do payload deve ser absoluto".to_string());
        }
        let encoded = payload.encode()?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| format!("relógio do sistema indisponível: {error}"))?
            .as_nanos();
        let dir = base.join(format!("specrust-clipboard-{}-{nonce}", std::process::id()));
        DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|error| format!("falha ao criar diretório privado: {error}"))?;
        let file = dir.join("payload.bin");
        let result = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)
            .and_then(|mut handle| handle.write_all(&encoded).and_then(|_| handle.sync_all()));
        if let Err(error) = result {
            let _ = remove_private_payload(&file);
            return Err(format!("falha ao gravar payload privado: {error}"));
        }
        if let Err(error) = validate_private_payload_path(&file) {
            let _ = remove_private_payload(&file);
            return Err(error);
        }
        Ok(Self { file, armed: true })
    }

    pub fn path(&self) -> &Path {
        &self.file
    }

    /// O helper já leu (ou vai ler) o arquivo: o pai não deve removê-lo.
    pub fn disarm(&mut self) {
        self.armed = false;
    }

    pub fn remove(&self) -> Result<(), String> {
        remove_private_payload(&self.file)
    }
}

impl Drop for PrivatePayload {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.remove();
        }
    }
}

/// Args do modo oculto `--clipboard-serve`, sempre sem shell.
pub fn clipboard_serve_args(path: &Path) -> Vec<std::ffi::OsString> {
    vec![CLIPBOARD_SERVE_FLAG.into(), path.as_os_str().to_owned()]
}

pub fn clipboard_serve_path_from_args(args: &[String]) -> Option<PathBuf> {
    if args.len() == 3 && args[1] == CLIPBOARD_SERVE_FLAG {
        Some(PathBuf::from(&args[2]))
    } else {
        None
    }
}

/// Extrai o uid efetivo (2º campo) da linha `Uid:` de `/proc/self/status`.
/// `/proc/self` é symlink de procfs pertencente a root, por isso não serve
/// para identificar o uid do processo; o campo `Uid:` reflete o uid real.
pub fn effective_uid_from_proc_status(status: &str) -> Option<u32> {
    let line = status.lines().find(|line| line.starts_with("Uid:"))?;
    let mut fields = line.trim_start_matches("Uid:").split_whitespace();
    let _real = fields.next()?.parse::<u32>().ok()?;
    let effective = fields.next()?.parse::<u32>().ok()?;
    let _saved = fields.next()?.parse::<u32>().ok()?;
    let _fs = fields.next()?.parse::<u32>().ok()?;
    if fields.next().is_some() {
        return None;
    }
    Some(effective)
}

fn current_effective_uid() -> Result<u32, String> {
    let status = fs::read_to_string("/proc/self/status")
        .map_err(|error| format!("falha ao ler /proc/self/status: {error}"))?;
    effective_uid_from_proc_status(&status)
        .ok_or_else(|| "campo Uid ausente ou malformado em /proc/self/status".to_string())
}

/// Valida que o payload é um arquivo regular absoluto, dentro de um diretório
/// privado `0700` pertencente ao uid atual, sem symlink em nenhum componente.
pub fn validate_private_payload_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("caminho do payload deve ser absoluto".to_string());
    }
    let mut current = path;
    loop {
        let metadata = fs::symlink_metadata(current)
            .map_err(|error| format!("falha ao inspecionar caminho do payload: {error}"))?;
        if metadata.file_type().is_symlink() {
            return Err("symlink não permitido no caminho do payload".to_string());
        }
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    let current_uid = current_effective_uid()?;
    let dir = path
        .parent()
        .ok_or_else(|| "caminho do payload sem diretório".to_string())?;
    let dir_meta = fs::symlink_metadata(dir)
        .map_err(|error| format!("falha ao inspecionar diretório privado: {error}"))?;
    if !dir_meta.is_dir() {
        return Err("pai do payload não é diretório".to_string());
    }
    if dir_meta.uid() != current_uid {
        return Err("diretório do payload não pertence ao uid atual".to_string());
    }
    if dir_meta.mode() & 0o777 != 0o700 {
        return Err("diretório do payload não tem modo privado 0700".to_string());
    }
    let file_meta = fs::symlink_metadata(path)
        .map_err(|error| format!("falha ao inspecionar arquivo do payload: {error}"))?;
    if !file_meta.is_file() {
        return Err("payload não é arquivo regular".to_string());
    }
    if file_meta.uid() != current_uid || file_meta.mode() & 0o777 != 0o600 {
        return Err("arquivo do payload não é privado 0600 do uid atual".to_string());
    }
    Ok(())
}

/// Abstração de reaping do filho para testar o handshake sem sessão gráfica.
pub trait HelperProcess {
    fn reap(&mut self) -> Result<(), String>;
    fn check_alive(&mut self) -> Result<(), String>;
}

impl HelperProcess for Child {
    fn reap(&mut self) -> Result<(), String> {
        let _ = self.kill();
        self.wait()
            .map(|_| ())
            .map_err(|error| format!("falha ao coletar helper: {error}"))
    }

    fn check_alive(&mut self) -> Result<(), String> {
        match self.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(status)) => {
                let _ = self.wait();
                Err(format!(
                    "helper encerrou antes de assumir a seleção: {status}"
                ))
            }
            Err(error) => {
                let _ = self.reap();
                Err(format!("falha ao consultar helper: {error}"))
            }
        }
    }
}

enum HelperLine {
    Stdout(String),
    Stderr(String),
}

fn helper_error_message(stdout: &str, stderr: &str) -> String {
    let primary = stdout
        .trim()
        .strip_prefix("ERROR ")
        .unwrap_or_else(|| stdout.trim());
    let mut parts = Vec::new();
    if !primary.is_empty() {
        parts.push(primary.to_string());
    }
    let stderr = stderr.trim();
    if !stderr.is_empty() && !primary.contains(stderr) {
        parts.push(stderr.to_string());
    }
    if parts.is_empty() {
        "causa não reportada pelo helper".to_string()
    } else {
        parts.join(" — ")
    }
}

/// Lê stdout e stderr do helper com timeout, coleta o filho em todos os
/// caminhos de falha e nunca declara sucesso sem `READY` confirmado.
fn handshake_with_readers<
    P: HelperProcess,
    O: BufRead + Send + 'static,
    E: BufRead + Send + 'static,
>(
    child: &mut P,
    mut stdout: O,
    mut stderr: E,
) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let tx_out = tx.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        let text = match stdout.read_line(&mut line) {
            Ok(_) => line,
            Err(error) => format!("ERROR {error}"),
        };
        let _ = tx_out.send(HelperLine::Stdout(text));
    });
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        let _ = tx.send(HelperLine::Stderr(text));
    });
    let mut stderr_text = String::new();
    let mut stdout_line: Option<String> = None;
    let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    while stdout_line.is_none() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(remaining) {
            Ok(HelperLine::Stdout(line)) => stdout_line = Some(line),
            Ok(HelperLine::Stderr(text)) => stderr_text.push_str(&text),
            Err(error) => {
                let _ = child.reap();
                let cause = helper_error_message(&stderr_text, &error.to_string());
                return Err(format!(
                    "helper de área de transferência não respondeu: {cause}"
                ));
            }
        }
    }
    let line = stdout_line.expect("linha de stdout recebida");
    if line.trim_end() == READY_LINE.trim_end() {
        return child.check_alive();
    }
    // O helper escreve ERROR e sai: dá um breve prazo para capturar o stderr.
    let stderr_deadline = Instant::now() + Duration::from_millis(100);
    while let Ok(HelperLine::Stderr(text)) =
        rx.recv_timeout(stderr_deadline.saturating_duration_since(Instant::now()))
    {
        stderr_text.push_str(&text);
        if !stderr_text.is_empty() {
            break;
        }
    }
    let _ = child.reap();
    let cause = helper_error_message(&line, &stderr_text);
    Err(format!("helper de área de transferência falhou: {cause}"))
}

/// Spawna o helper desanexado e aguarda o sinal de que ele assumiu a seleção.
pub fn spawn_clipboard_helper(payload: &ClipboardPayload) -> Result<Child, String> {
    let mut private = PrivatePayload::create(payload, &std::env::temp_dir())?;
    validate_private_payload_path(private.path())?;
    let exe = std::env::current_exe()
        .map_err(|error| format!("falha a localizar o binário specrust: {error}"))?;
    let mut child = Command::new(exe)
        .args(clipboard_serve_args(private.path()))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("falha ao iniciar helper de área de transferência: {error}"))?;
    let (stdout, stderr) = match (child.stdout.take(), child.stderr.take()) {
        (Some(stdout), Some(stderr)) => (stdout, stderr),
        _ => {
            let _ = child.reap();
            return Err("helper de área de transferência sem canais de handshake".to_string());
        }
    };
    match handshake_with_readers(&mut child, BufReader::new(stdout), BufReader::new(stderr)) {
        Ok(()) => {
            private.disarm();
            Ok(child)
        }
        Err(error) => Err(error),
    }
}

/// Ponto de entrada do modo oculto: valida e lê o payload privado, assume a
/// seleção em foreground e só então remove arquivo e diretório, inclusive em
/// caso de erro.
pub fn run_clipboard_serve(path: &Path) -> Result<(), String> {
    match serve_clipboard(path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let safe = error.replace(['\r', '\n'], " ");
            let _ = writeln!(std::io::stdout(), "ERROR {safe}");
            let _ = std::io::stdout().flush();
            Err(error)
        }
    }
}

fn serve_clipboard(path: &Path) -> Result<(), String> {
    let result = (|| -> Result<(), String> {
        validate_private_payload_path(path)?;
        let bytes =
            fs::read(path).map_err(|error| format!("falha ao ler payload do helper: {error}"))?;
        if bytes.len() > MAX_PAYLOAD_BYTES {
            return Err("payload do helper grande demais".to_string());
        }
        let payload = ClipboardPayload::decode(&bytes)?;
        let mut clipboard = Clipboard::new().map_err(|error| error.to_string())?;
        // Primeiro assume a seleção com um prazo curto, para só então sinalizar
        // ao pai que a posse já é do helper (e não mais do pai que vai sair).
        let deadline = Instant::now() + Duration::from_millis(150);
        set_clipboard(&mut clipboard, &payload, Some(deadline))?;
        // Remoção só após assumir a seleção com sucesso; ainda assim limpa em
        // todos os caminhos no bloco abaixo.
        remove_private_payload(path)?;
        {
            let mut stdout = std::io::stdout();
            writeln!(stdout, "{READY_LINE}").map_err(|error| error.to_string())?;
            stdout.flush().map_err(|error| error.to_string())?;
        }
        // Agora bloqueia servindo requests até outra aplicação substituir a seleção.
        set_clipboard(&mut clipboard, &payload, None)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = remove_private_payload(path);
    }
    result
}

fn set_clipboard(
    clipboard: &mut Clipboard,
    payload: &ClipboardPayload,
    deadline: Option<Instant>,
) -> Result<(), String> {
    let builder = clipboard.set();
    let builder = match deadline {
        Some(deadline) => builder.wait_until(deadline),
        None => builder.wait(),
    };
    match payload {
        ClipboardPayload::Text(text) => builder
            .text(text.clone())
            .map_err(|error| error.to_string()),
        ClipboardPayload::Image {
            rgba,
            width,
            height,
        } => builder
            .image(ImageData {
                width: *width as usize,
                height: *height as usize,
                bytes: Cow::Borrowed(rgba),
            })
            .map_err(|error| error.to_string()),
    }
}

/// Remove arquivo e diretório privado, tolerando `NotFound` em qualquer um
/// dos dois e sempre tentando remover ambos (sem deixar diretório órfão).
fn remove_private_payload(path: &Path) -> Result<(), String> {
    let dir = path
        .parent()
        .ok_or_else(|| "caminho do payload sem diretório".to_string())?;
    let file_error = match fs::remove_file(path) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!("falha ao remover payload: {error}")),
    };
    let dir_error = match fs::remove_dir(dir) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!("falha ao remover diretório privado: {error}")),
    };
    match (file_error, dir_error) {
        (Some(error), _) | (_, Some(error)) => Err(error),
        (None, None) => Ok(()),
    }
}

/// Realiza a cópia e, se houver conteúdo, já entrega a posse ao helper antes
/// de um processo curto terminar.
pub fn copy_and_handoff_text(text: &str) -> Result<(), String> {
    let mut owner = ClipboardOwner::new();
    owner.copy_text(text)?;
    owner.prepare_quit()
}

pub fn copy_and_handoff_image(rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
    let mut owner = ClipboardOwner::new();
    owner.copy_image(rgba, width, height)?;
    owner.prepare_quit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeBackend;

    impl ClipboardBackend for FakeBackend {
        fn set_text(&mut self, _text: &str) -> Result<(), String> {
            Ok(())
        }

        fn set_image(&mut self, _rgba: &[u8], _width: u32, _height: u32) -> Result<(), String> {
            Ok(())
        }
    }

    static FAKE_CREATED: AtomicUsize = AtomicUsize::new(0);

    fn make_fake() -> Result<FakeBackend, String> {
        FAKE_CREATED.fetch_add(1, Ordering::SeqCst);
        Ok(FakeBackend)
    }

    fn fail_fake() -> Result<FakeBackend, String> {
        Err("sem display".to_string())
    }

    #[test]
    fn clipboard_owner_keeps_instance_across_copies_and_records_payload() {
        FAKE_CREATED.store(0, Ordering::SeqCst);
        let mut owner = ClipboardOwner::with_factory(make_fake);
        assert!(!owner.has_backend());
        owner.copy_text("primeiro").unwrap();
        owner.copy_image(&[9, 8, 7, 6], 1, 1).unwrap();
        owner.copy_text("segundo").unwrap();
        assert_eq!(FAKE_CREATED.load(Ordering::SeqCst), 1);
        assert!(owner.has_backend());
        assert_eq!(
            owner.last_payload(),
            Some(&ClipboardPayload::Text("segundo".to_string()))
        );
        assert!(owner.copy_image(&[0; 4], 2, 2).is_err());
    }

    #[test]
    fn clipboard_owner_reports_backend_creation_error() {
        let mut owner = ClipboardOwner::with_factory(fail_fake);
        assert_eq!(owner.copy_text("x").unwrap_err(), "sem display");
        assert!(!owner.has_backend());
    }

    #[test]
    fn private_payload_has_restricted_permissions_and_roundtrips() {
        use std::os::unix::fs::PermissionsExt;

        let base = std::env::temp_dir().join(format!("specrust-cb-test-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let payload = ClipboardPayload::Image {
            rgba: vec![1, 2, 3, 255, 4, 5, 6, 255],
            width: 2,
            height: 1,
        };
        let private = PrivatePayload::create(&payload, &base).unwrap();
        let dir_mode = fs::metadata(private.path().parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        let file_mode = fs::metadata(private.path()).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
        assert_eq!(
            ClipboardPayload::decode(&fs::read(private.path()).unwrap()).unwrap(),
            payload
        );
        let path = private.path().to_path_buf();
        private.remove().unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir(base);
    }

    #[test]
    fn clipboard_serve_args_have_no_shell_and_use_safe_path() {
        let path = Path::new("/tmp/specrust-clipboard-123/payload.bin");
        let args = clipboard_serve_args(path);
        assert_eq!(args.len(), 2);
        assert_eq!(args[0], CLIPBOARD_SERVE_FLAG);
        assert_eq!(args[1], path.as_os_str());
        assert_eq!(
            clipboard_serve_path_from_args(&["specrust-gpui".into(), "--version".into()]),
            None
        );
        assert_eq!(
            clipboard_serve_path_from_args(&[
                "specrust-gpui".into(),
                CLIPBOARD_SERVE_FLAG.into(),
                path.to_string_lossy().into_owned()
            ]),
            Some(path.to_path_buf())
        );
    }

    #[test]
    fn copy_text_reports_error_without_display_or_fails_cleanly() {
        match copy_and_handoff_text("SpecRust clipboard test") {
            Ok(()) => {
                let mut clipboard = Clipboard::new().unwrap();
                assert_eq!(clipboard.get_text().unwrap(), "SpecRust clipboard test");
            }
            Err(error) => assert!(!error.is_empty()),
        }
    }

    #[test]
    fn copy_image_rejects_invalid_dimensions() {
        assert!(copy_and_handoff_image(&[], 0, 10).is_err());
        assert!(copy_and_handoff_image(&[0; 4], 2, 2).is_err());
    }

    #[derive(Default)]
    struct FakeChild {
        reaped: Arc<AtomicUsize>,
        alive_checks: Arc<AtomicUsize>,
        already_exited: bool,
    }

    impl HelperProcess for FakeChild {
        fn reap(&mut self) -> Result<(), String> {
            self.reaped.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn check_alive(&mut self) -> Result<(), String> {
            self.alive_checks.fetch_add(1, Ordering::SeqCst);
            if self.already_exited {
                Err("helper encerrou antes de assumir a seleção".to_string())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn failing_helper_reports_real_cause_and_reaps_child() {
        let mut child = FakeChild::default();
        let reaped = child.reaped.clone();
        let error = handshake_with_readers(
            &mut child,
            BufReader::new(Cursor::new("ERROR clipboard sem WAYLAND_DISPLAY\n")),
            BufReader::new(Cursor::new(
                "arboard: failed to connect to Wayland compositor\n",
            )),
        )
        .unwrap_err();
        assert!(error.contains("clipboard sem WAYLAND_DISPLAY"), "{error}");
        assert!(
            error.contains("failed to connect to Wayland compositor"),
            "{error}"
        );
        assert_eq!(reaped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn ready_helper_is_not_reaped_and_empty_error_is_never_returned() {
        let mut child = FakeChild::default();
        let alive = child.alive_checks.clone();
        let reaped = child.reaped.clone();
        assert!(
            handshake_with_readers(
                &mut child,
                BufReader::new(Cursor::new("READY\n")),
                BufReader::new(Cursor::new("")),
            )
            .is_ok()
        );
        assert_eq!(alive.load(Ordering::SeqCst), 1);
        assert_eq!(reaped.load(Ordering::SeqCst), 0);

        let mut child = FakeChild::default();
        let error = handshake_with_readers(
            &mut child,
            BufReader::new(Cursor::new("")),
            BufReader::new(Cursor::new("")),
        )
        .unwrap_err();
        assert!(!error.trim().is_empty());
        assert!(error.contains("causa não reportada"), "{error}");
    }

    #[test]
    fn effective_uid_from_proc_status_parses_non_root_and_rejects_malformed() {
        assert_eq!(
            effective_uid_from_proc_status("Name:\tspecrust\nUid:\t1001\t1001\t1001\t1001\n"),
            Some(1001)
        );
        assert_eq!(
            effective_uid_from_proc_status("Uid:\t1001\t1002\t1001\t1001\n"),
            Some(1002)
        );
        assert_eq!(effective_uid_from_proc_status("Name:\tspecrust\n"), None);
        assert_eq!(effective_uid_from_proc_status("Uid:\t1001\t1001\n"), None);
        assert_eq!(
            effective_uid_from_proc_status("Uid:\t1001\tx\t1001\t1001\n"),
            None
        );
        assert_eq!(
            effective_uid_from_proc_status("Uid:\t1001\t1001\t1001\t1001\t999\n"),
            None
        );
        assert_eq!(
            current_effective_uid().unwrap(),
            effective_uid_from_proc_status(&fs::read_to_string("/proc/self/status").unwrap())
                .unwrap()
        );
    }

    #[test]
    fn private_payload_path_validation_rejects_relative_wide_and_symlink() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let base = std::env::temp_dir().join(format!("specrust-cb-valid-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        fs::set_permissions(&base, fs::Permissions::from_mode(0o700)).unwrap();
        let good_dir = base.join("good");
        DirBuilder::new().mode(0o700).create(&good_dir).unwrap();
        let good = good_dir.join("payload.bin");
        fs::write(&good, b"x").unwrap();
        fs::set_permissions(&good, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(validate_private_payload_path(&good).is_ok());
        assert!(validate_private_payload_path(Path::new("relative/payload.bin")).is_err());

        let wide_dir = base.join("wide");
        DirBuilder::new().mode(0o755).create(&wide_dir).unwrap();
        let wide = wide_dir.join("payload.bin");
        fs::write(&wide, b"x").unwrap();
        assert!(validate_private_payload_path(&wide).is_err());

        let link = base.join("link");
        symlink(&good_dir, &link).unwrap();
        assert!(validate_private_payload_path(&link.join("payload.bin")).is_err());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn payload_cleanup_removes_file_and_dir_even_when_file_is_missing() {
        let base = std::env::temp_dir().join(format!("specrust-cb-clean-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let private = PrivatePayload::create(&ClipboardPayload::Text("x".into()), &base).unwrap();
        let dir = private.path().parent().unwrap().to_path_buf();
        fs::remove_file(private.path()).unwrap();
        private.remove().unwrap();
        assert!(!dir.exists());

        // Simula falha do helper com payload inválido: nenhum órfão permanece.
        let mut private =
            PrivatePayload::create(&ClipboardPayload::Text("x".into()), &base).unwrap();
        let dir = private.path().parent().unwrap().to_path_buf();
        fs::write(private.path(), b"corrompido").unwrap();
        let file = private.path().to_path_buf();
        private.disarm();
        assert!(serve_clipboard(&file).is_err());
        assert!(!file.exists());
        assert!(!dir.exists());
        drop(private);
        let _ = fs::remove_dir(base);
    }
}
