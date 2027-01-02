//! "Encrypt chat files": saved chats, memories and keepsakes sealed to the user's Windows
//! account with DPAPI. Nothing about what is sent to the AI changes.

use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const MAGIC: &str = "DDLC-DPAPI:1:";
static ON: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// `plain` as one line of text that only this Windows account can read back.
pub fn seal(plain: &[u8]) -> io::Result<String> {
    Ok(format!("{MAGIC}{}", STANDARD.encode(dpapi(plain, true)?)))
}

/// What was sealed. Anything that wasn't comes back as it is.
pub fn unseal(stored: Vec<u8>) -> io::Result<Vec<u8>> {
    let Some(rest) = stored.strip_prefix(MAGIC.as_bytes()) else {
        return Ok(stored);
    };
    let bytes = STANDARD.decode(rest.trim_ascii_end()).map_err(io::Error::other)?;
    dpapi(&bytes, false)
}

#[cfg(windows)]
fn dpapi(input: &[u8], protect: bool) -> io::Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(input.len()).map_err(io::Error::other)?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: the input outlives the call, which only reads it; `out` is Windows' to fill.
    let ok = unsafe {
        if protect {
            CryptProtectData(&input_blob, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags, &mut out)
        } else {
            CryptUnprotectData(&input_blob, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags, &mut out)
        }
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success `out` holds that many bytes, which are ours to free.
    unsafe {
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}

#[cfg(not(windows))]
fn dpapi(_: &[u8], _: bool) -> io::Result<Vec<u8>> {
    Err(io::Error::other("Encrypting chat files needs Windows."))
}

/// Replaces `path` with `stored`, only once a copy on disk reads back as `plain`.
fn replace(path: &Path, stored: &[u8], plain: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".new");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(stored)?;
    file.sync_all()?;
    drop(file);
    let back = std::fs::read(&tmp)?;
    let reads_back = if stored == plain {
        back == plain
    } else {
        let lines = back.split(|&b| b == b'\n');
        let opened: io::Result<Vec<_>> = lines.map(|line| unseal(line.to_vec())).collect();
        opened?.join(&b'\n') == plain
    };
    if !reads_back {
        return Err(io::Error::other("the new file didn't read back"));
    }
    std::fs::rename(&tmp, path)
}

/// Writes a file of the user's, sealed if that is switched on.
pub fn write(path: &Path, plain: &[u8]) -> io::Result<()> {
    if on() {
        replace(path, seal(plain)?.as_bytes(), plain)
    } else {
        replace(path, plain, plain)
    }
}

/// Seals or opens every chat, memory and keepsake file in `folder`, backups included, to
/// match the setting. A file that can't be converted stays as it was; their names come back.
pub fn convert_folder(folder: &Path) -> Vec<String> {
    let mut failed = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else { return failed };
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.is_file()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !["chat_sessions", "memories", "keepsakes"].iter().any(|k| name.starts_with(k)) {
            continue;
        }
        if convert(&path, name.contains(".journal")).is_err() {
            failed.push(name);
        }
    }
    failed
}

/// A journal is sealed line by line, as it is added to.
fn convert(path: &Path, by_line: bool) -> io::Result<()> {
    let stored = std::fs::read(path)?;
    let parts: Vec<&[u8]> = if by_line {
        stored.split(|&b| b == b'\n').collect()
    } else {
        vec![&stored]
    };
    let mut plain = Vec::new();
    let mut new = Vec::new();
    for part in parts {
        let opened = unseal(part.to_vec())?;
        new.push(if on() && !opened.is_empty() { seal(&opened)?.into_bytes() } else { opened.clone() });
        plain.push(opened);
    }
    replace(path, &new.join(&b'\n'), &plain.join(&b'\n'))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    // One test, and no switching on: the switch is shared by all tests running at once.
    #[test]
    fn seals_and_opens_files() {
        let sealed = seal(b"made up chat").unwrap();
        assert!(!sealed.contains("made up"));
        assert_eq!(unseal(sealed.clone().into_bytes()).unwrap(), b"made up chat");
        assert_eq!(unseal(b"{}".to_vec()).unwrap(), b"{}");
        let dir = tempfile::tempdir().unwrap();
        let backup = dir.path().join("chat_sessions.json.bak");
        std::fs::write(&backup, &sealed).unwrap();
        let broken = dir.path().join("memories.json");
        std::fs::write(&broken, format!("{MAGIC}AAAA")).unwrap();
        // Switched off: sealed files are opened, and one that can't be stays.
        assert_eq!(convert_folder(dir.path()), ["memories.json"]);
        assert_eq!(std::fs::read(&backup).unwrap(), b"made up chat");
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), format!("{MAGIC}AAAA"));
        replace(&backup, sealed.as_bytes(), b"made up chat").unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), sealed);
        assert!(replace(&backup, sealed.as_bytes(), b"something else").is_err());
        // The history opens a sealed file, journal lines and all.
        use crate::history::{HistoryRepository, JsonHistoryRepository};
        let path = dir.path().join("h.json");
        let line = r#"{"id":ID,"at":0,"entry":{"type":"user_action","timestamp":"t","action":"hi"}}"#
            .replace("ID", &crate::character::Character::Monika.channel_id().to_string());
        std::fs::write(&path, seal(br#"{"version":2,"channels":[]}"#).unwrap()).unwrap();
        std::fs::write(path.with_extension("journal"), seal(line.as_bytes()).unwrap()).unwrap();
        let history = JsonHistoryRepository::open(path);
        assert_eq!(history.entries(crate::character::Character::Monika).len(), 1);
    }
}
