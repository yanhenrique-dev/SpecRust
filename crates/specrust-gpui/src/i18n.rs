//! Tradução gettext (`.mo`) em Rust puro, substituindo `KLocalizedString`/QTranslator.
//!
//! Lê o catálogo `<locale>/LC_MESSAGES/specrust.mo` (ou o diretório indicado
//! por `SPECRUST_LOCALE_DIR`) e resolve `LC_ALL`/`LC_MESSAGES`/`LANG`.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default)]
pub struct Translator {
    catalog: HashMap<String, String>,
}

impl Translator {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_mo_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 28 {
            return Err("MO truncado".to_string());
        }
        let little_endian = match &bytes[0..4] {
            [0xde, 0x12, 0x04, 0x95] => true,
            [0x95, 0x04, 0x12, 0xde] => false,
            _ => return Err("MO com magic inválido".to_string()),
        };
        let read_u32 = |offset: usize| -> Result<u32, String> {
            let slice = bytes
                .get(offset..offset + 4)
                .ok_or_else(|| "MO truncado".to_string())?;
            let arr = [slice[0], slice[1], slice[2], slice[3]];
            Ok(if little_endian {
                u32::from_le_bytes(arr)
            } else {
                u32::from_be_bytes(arr)
            })
        };
        let count = read_u32(8)? as usize;
        let orig_table = read_u32(12)? as usize;
        let trans_table = read_u32(16)? as usize;
        let read_string = |len: usize, off: usize| -> Result<String, String> {
            let slice = bytes
                .get(off..off.saturating_add(len))
                .ok_or_else(|| "MO truncado".to_string())?;
            Ok(String::from_utf8_lossy(slice).into_owned())
        };
        let mut catalog = HashMap::new();
        for index in 0..count {
            let orig_entry = orig_table + index * 8;
            let trans_entry = trans_table + index * 8;
            let orig_len = read_u32(orig_entry)? as usize;
            let orig_off = read_u32(orig_entry + 4)? as usize;
            let trans_len = read_u32(trans_entry)? as usize;
            let trans_off = read_u32(trans_entry + 4)? as usize;
            if orig_len == 0 {
                continue; // header
            }
            let orig = read_string(orig_len, orig_off)?;
            let trans = read_string(trans_len, trans_off)?;
            if trans.is_empty() {
                continue;
            }
            let key = normalize_key(&orig);
            let value = trans.split('\0').next().unwrap_or("").to_string();
            if !key.is_empty() && !value.is_empty() {
                catalog.insert(key, value);
            }
        }
        Ok(Self { catalog })
    }

    pub fn load_file(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        Self::from_mo_bytes(&bytes)
    }

    pub fn load_for_locale(base_dir: &Path, locale: &str) -> Option<Self> {
        let base = locale.split('.').next().unwrap_or(locale);
        let mut candidates = vec![base.to_string()];
        if let Some((language, _)) = base.split_once('_') {
            candidates.push(language.to_string());
        }
        for candidate in candidates {
            let path = base_dir
                .join(&candidate)
                .join("LC_MESSAGES")
                .join("specrust.mo");
            if let Ok(translator) = Self::load_file(&path) {
                return Some(translator);
            }
        }
        None
    }

    pub fn lookup(&self, key: &str) -> Option<&str> {
        self.catalog.get(key).map(String::as_str)
    }

    pub fn tr(&self, msgid: &str) -> String {
        self.lookup(msgid)
            .map(str::to_string)
            .unwrap_or_else(|| msgid.to_string())
    }

    pub fn tr_ctx(&self, context: &str, msgid: &str) -> String {
        let key = format!("{context}\x04{msgid}");
        self.lookup(&key)
            .or_else(|| self.lookup(msgid))
            .map(str::to_string)
            .unwrap_or_else(|| msgid.to_string())
    }

    pub fn locale(&self) -> Option<&str> {
        self.catalog.get("__locale__").map(String::as_str)
    }
}

fn normalize_key(orig: &str) -> String {
    if let Some((context, rest)) = orig.split_once('\x04') {
        let singular = rest.split('\0').next().unwrap_or(rest);
        format!("{context}\x04{singular}")
    } else {
        orig.split('\0').next().unwrap_or(orig).to_string()
    }
}

pub fn resolve_locale<F>(get_var: F) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Some(value) = get_var(key)
            && !value.trim().is_empty()
        {
            let value = value.trim();
            if value == "C" || value == "POSIX" {
                return None;
            }
            if value == "C.UTF-8" || value == "C.utf8" {
                return None;
            }
            return Some(value.to_string());
        }
    }
    None
}

pub fn locale_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SPECRUST_LOCALE_DIR") {
        return PathBuf::from(dir);
    }
    PathBuf::from("/usr/share/locale")
}

fn load_default_translator() -> Translator {
    let Some(locale) = resolve_locale(|key| std::env::var(key).ok()) else {
        return Translator::empty();
    };
    Translator::load_for_locale(&locale_dir(), &locale).unwrap_or_default()
}

static TRANSLATOR: OnceLock<Translator> = OnceLock::new();

pub fn init_default() -> &'static Translator {
    TRANSLATOR.get_or_init(load_default_translator)
}

pub fn tr(msgid: &str) -> String {
    init_default().tr(msgid)
}

pub fn tr_ctx(context: &str, msgid: &str) -> String {
    init_default().tr_ctx(context, msgid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mo(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut ids = Vec::new();
        let mut strs = Vec::new();
        for (id, st) in entries {
            ids.push(id.as_bytes().to_vec());
            strs.push(st.as_bytes().to_vec());
        }
        let count = entries.len() as u32;
        let orig_table = 28u32;
        let trans_table = orig_table + count * 8;
        let mut data_offset = trans_table + count * 8;
        let mut orig_meta = Vec::new();
        let mut trans_meta = Vec::new();
        for id in &ids {
            orig_meta.push((id.len() as u32, data_offset));
            data_offset += id.len() as u32 + 1;
        }
        for st in &strs {
            trans_meta.push((st.len() as u32, data_offset));
            data_offset += st.len() as u32 + 1;
        }
        let mut out = Vec::new();
        out.extend_from_slice(&0x950412deu32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&orig_table.to_le_bytes());
        out.extend_from_slice(&trans_table.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for (len, off) in &orig_meta {
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&off.to_le_bytes());
        }
        for (len, off) in &trans_meta {
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&off.to_le_bytes());
        }
        for id in &ids {
            out.extend_from_slice(id);
            out.push(0);
        }
        // A tabela de offsets foi calculada com ids e strs juntos; para este
        // teste precisamos intercalar? Não: offsets acima já consideram ids
        // primeiro e depois strs.
        for st in &strs {
            out.extend_from_slice(st);
            out.push(0);
        }
        // Recalcula offsets de tradução (ids e strs não intercalados).
        let ids_total: usize = ids.iter().map(|id| id.len() + 1).sum();
        let mut cursor = 28 + (count as usize) * 16 + ids_total;
        for (index, st) in strs.iter().enumerate() {
            let entry = (trans_table as usize) + index * 8;
            out[entry + 4..entry + 8].copy_from_slice(&(cursor as u32).to_le_bytes());
            cursor += st.len() + 1;
        }
        out
    }

    #[test]
    fn parses_plain_context_and_plural_entries() {
        let mo = make_mo(&[
            ("", "Content-Type: text/plain\n"),
            ("Hello", "Olá"),
            ("@action\x04Quit", "Sair"),
            ("one\x00many", "um\x00muitos"),
        ]);
        let translator = Translator::from_mo_bytes(&mo).unwrap();
        assert_eq!(translator.tr("Hello"), "Olá");
        assert_eq!(translator.tr_ctx("@action", "Quit"), "Sair");
        assert_eq!(translator.tr_ctx("@action", "Other"), "Other");
        assert_eq!(translator.tr("one"), "um");
        assert_eq!(translator.tr("missing"), "missing");
    }

    #[test]
    fn resolves_locale_priority_and_skips_c_locales() {
        let vars = |pairs: &[(&str, &str)]| {
            let map: HashMap<String, String> = pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            move |key: &str| map.get(key).cloned()
        };
        assert_eq!(
            resolve_locale(vars(&[("LANG", "pt_BR.UTF-8")])),
            Some("pt_BR.UTF-8".to_string())
        );
        assert_eq!(
            resolve_locale(vars(&[("LC_ALL", "C"), ("LANG", "pt_BR.UTF-8")])),
            None
        );
        assert_eq!(
            resolve_locale(vars(&[
                ("LC_ALL", "de_DE.UTF-8"),
                ("LC_MESSAGES", "pt_BR.UTF-8")
            ])),
            Some("de_DE.UTF-8".to_string())
        );
        assert_eq!(resolve_locale(vars(&[("LC_ALL", "C.UTF-8")])), None);
    }
}
