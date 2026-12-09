use std::io::Read;
use std::path::Path;

/// The secret kept in that file, made the first time: 48 hex digits from the kernel's
/// random source, in a file only its owner may read. Two programs that both read it know
/// each other, like the Spotify bridge and the extension inside Spotify.
pub fn secret(path: &Path) -> std::io::Result<String> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let text = text.trim();
        if text.len() >= 32 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(text.to_string());
        }
    }
    let mut bytes = [0u8; 24];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let secret: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(path)?, secret.as_bytes())?;
    Ok(secret)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_secret_is_made_once_and_kept() {
        let path = std::env::temp_dir().join(format!("tau-config-{}-secret/token", std::process::id()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        let first = secret(&path).unwrap();
        assert_eq!(first.len(), 48);
        assert_eq!(secret(&path).unwrap(), first);
        std::fs::write(&path, "short").unwrap();
        assert_ne!(secret(&path).unwrap(), "short", "a broken file gets a new secret");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
