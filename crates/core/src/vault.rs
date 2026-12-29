
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const MAGIC: &[u8; 4] = b"LKV1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const HEADER_LEN: usize = 4 + 12 + SALT_LEN + NONCE_LEN;

#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Login {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub app_match: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub title_match: String,
}

#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Card {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub expiry: String,
    #[serde(default)]
    pub holder: String,
    #[serde(default)]
    pub cvc: String,
}

impl Card {
    pub fn masked(&self) -> String {
        let digits: Vec<char> = self.number.chars().filter(|c| c.is_ascii_digit()).collect();
        let n = digits.len();
        let tail: String = digits[n.saturating_sub(4)..].iter().collect();
        format!("•••• {tail}")
    }
}

pub fn clean_domain(s: &str) -> String {
    let t = s.trim().to_lowercase();
    let t = t.split("://").last().unwrap_or("");
    let t = t.split(['/', '?', '#', ':']).next().unwrap_or("");
    t.strip_prefix("www.").unwrap_or(t).trim_matches('.').to_string()
}

pub fn split_list(s: &str) -> Vec<String> {
    s.split([',', ';', '\n']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

pub fn clean_domains(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for d in split_list(s).iter().map(|d| clean_domain(d)) {
        if !d.is_empty() && !out.contains(&d) {
            out.push(d);
        }
    }
    out.join(", ")
}

pub fn clean_apps(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for a in split_list(s) {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(&a)) {
            out.push(a);
        }
    }
    out.join(", ")
}

impl Login {
    pub fn apps(&self) -> Vec<String> {
        split_list(&self.app_match).into_iter().map(|a| a.to_lowercase()).collect()
    }

    pub fn domains(&self) -> Vec<String> {
        split_list(&self.domain).iter().map(|d| clean_domain(d)).filter(|d| !d.is_empty()).collect()
    }

    pub fn matches_app(&self, app_id: &str) -> bool {
        let id = app_id.to_lowercase();
        self.apps().iter().any(|m| id.contains(m.as_str()))
    }

    pub fn matches_domain(&self, domain: &str) -> bool {
        let theirs = clean_domain(domain);
        !theirs.is_empty() && self.domains().iter().any(|mine| theirs == *mine || theirs.ends_with(&format!(".{mine}")))
    }

    pub fn matches_title(&self, title: &str) -> bool {
        let m = self.title_match.trim().to_lowercase();
        !m.is_empty() && title.to_lowercase().contains(&m)
    }

    pub fn rank(&self, app: Option<&str>, title: Option<&str>, domain: Option<&str>) -> u8 {
        let app_ok = app.is_some_and(|a| self.matches_app(a));
        let domain_ok = domain.is_some_and(|d| self.matches_domain(d));
        let title_ok = domain.is_none() && title.is_some_and(|t| self.matches_title(t));
        let site_ok = domain_ok || title_ok;
        let site_conflict = !self.domains().is_empty() && domain.is_some_and(|d| !self.matches_domain(d));
        if app_ok && site_ok {
            2
        } else if app_ok && !site_conflict {
            1
        } else {
            0
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct VaultData {
    #[serde(default)]
    pub logins: Vec<Login>,
    #[serde(default)]
    pub cards: Vec<Card>,
    #[serde(default)]
    pub totp_secret: String,
}

impl fmt::Debug for VaultData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VaultData {{ {} logins, {} cards }}", self.logins.len(), self.cards.len())
    }
}

#[derive(Debug)]
pub enum VaultError {
    BadPasswordOrCorrupt,
    Format(&'static str),
    Io(io::Error),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::BadPasswordOrCorrupt => write!(f, "неверный мастер-пароль или файл повреждён"),
            VaultError::Format(m) => write!(f, "неверный формат сейфа: {m}"),
            VaultError::Io(e) => write!(f, "ошибка файла: {e}"),
        }
    }
}

impl From<io::Error> for VaultError {
    fn from(e: io::Error) -> Self {
        VaultError::Io(e)
    }
}

#[derive(Clone, Copy)]
struct KdfParams {
    m_kib: u32,
    t: u32,
    p: u32,
}

const DEFAULT_KDF: KdfParams = KdfParams { m_kib: 64 * 1024, t: 3, p: 1 };

fn validate_kdf(k: KdfParams) -> Result<(), VaultError> {
    if k.m_kib < 8 * 1024 || k.m_kib > 1024 * 1024 || k.t == 0 || k.t > 16 || k.p == 0 || k.p > 8 {
        return Err(VaultError::Format("kdf params"));
    }
    Ok(())
}

fn derive_key(password: &str, salt: &[u8], k: KdfParams) -> Result<Zeroizing<[u8; 32]>, VaultError> {
    validate_kdf(k)?;
    let params = Params::new(k.m_kib, k.t, k.p, Some(32)).map_err(|_| VaultError::Format("kdf params"))?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|_| VaultError::Format("kdf"))?;
    Ok(key)
}

pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut b);
    b
}

pub fn default_path() -> PathBuf {
    let cfg = crate::Config::default_path();
    cfg.parent().map(|d| d.join("vault.bin")).unwrap_or_else(|| PathBuf::from("vault.bin"))
}

pub struct Vault {
    key: Zeroizing<[u8; 32]>,
    salt: [u8; SALT_LEN],
    kdf: KdfParams,
    pub data: VaultData,
}

impl Vault {
    pub fn create(password: &str) -> Result<Vault, VaultError> {
        Self::create_with(password, DEFAULT_KDF)
    }

    fn create_with(password: &str, kdf: KdfParams) -> Result<Vault, VaultError> {
        let mut salt = [0u8; SALT_LEN];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        let key = derive_key(password, &salt, kdf)?;
        Ok(Vault { key, salt, kdf, data: VaultData::default() })
    }

    pub fn encrypt(&self) -> Result<Vec<u8>, VaultError> {
        let mut nonce = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let mut header = Vec::with_capacity(HEADER_LEN);
        header.extend_from_slice(MAGIC);
        header.extend_from_slice(&self.kdf.m_kib.to_le_bytes());
        header.extend_from_slice(&self.kdf.t.to_le_bytes());
        header.extend_from_slice(&self.kdf.p.to_le_bytes());
        header.extend_from_slice(&self.salt);
        header.extend_from_slice(&nonce);
        let plain = Zeroizing::new(serde_json::to_vec(&self.data).map_err(|_| VaultError::Format("serialize"))?);
        let cipher = XChaCha20Poly1305::new(self.key.as_ref().into());
        let ct = cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad: &header })
            .map_err(|_| VaultError::Format("encrypt"))?;
        header.extend_from_slice(&ct);
        Ok(header)
    }

    pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vault, VaultError> {
        if bytes.len() < HEADER_LEN + 16 || &bytes[..4] != MAGIC {
            return Err(VaultError::Format("header"));
        }
        let u = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let kdf = KdfParams { m_kib: u(4), t: u(8), p: u(12) };
        let mut salt = [0u8; SALT_LEN];
        salt.copy_from_slice(&bytes[16..16 + SALT_LEN]);
        let nonce = &bytes[16 + SALT_LEN..HEADER_LEN];
        let key = derive_key(password, &salt, kdf)?;
        let cipher = XChaCha20Poly1305::new(key.as_ref().into());
        let plain = Zeroizing::new(
            cipher
                .decrypt(XNonce::from_slice(nonce), Payload { msg: &bytes[HEADER_LEN..], aad: &bytes[..HEADER_LEN] })
                .map_err(|_| VaultError::BadPasswordOrCorrupt)?,
        );
        let data: VaultData = serde_json::from_slice(&plain).map_err(|_| VaultError::Format("payload"))?;
        Ok(Vault { key, salt, kdf, data })
    }

    pub fn open(path: &Path, password: &str) -> Result<Vault, VaultError> {
        Self::decrypt(&std::fs::read(path)?, password)
    }

    pub fn key_bytes(&self) -> [u8; 32] {
        *self.key
    }

    pub fn open_with_key(path: &Path, key: [u8; 32]) -> Result<Vault, VaultError> {
        let bytes = std::fs::read(path)?;
        if bytes.len() < HEADER_LEN + 16 || &bytes[..4] != MAGIC {
            return Err(VaultError::Format("header"));
        }
        let u = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let kdf = KdfParams { m_kib: u(4), t: u(8), p: u(12) };
        validate_kdf(kdf)?;
        let mut salt = [0u8; SALT_LEN];
        salt.copy_from_slice(&bytes[16..16 + SALT_LEN]);
        let nonce = &bytes[16 + SALT_LEN..HEADER_LEN];
        let key = Zeroizing::new(key);
        let cipher = XChaCha20Poly1305::new(key.as_ref().into());
        let plain = Zeroizing::new(
            cipher
                .decrypt(XNonce::from_slice(nonce), Payload { msg: &bytes[HEADER_LEN..], aad: &bytes[..HEADER_LEN] })
                .map_err(|_| VaultError::BadPasswordOrCorrupt)?,
        );
        let data: VaultData = serde_json::from_slice(&plain).map_err(|_| VaultError::Format("payload"))?;
        Ok(Vault { key, salt, kdf, data })
    }

    pub fn wrap_with_pin(pin: &str, key: &[u8; 32]) -> Result<Vec<u8>, VaultError> {
        let mut salt = [0u8; SALT_LEN];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        let mut nonce = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let mut header = Vec::new();
        header.extend_from_slice(b"LKP2");
        header.extend_from_slice(&PIN_KDF.m_kib.to_le_bytes());
        header.extend_from_slice(&PIN_KDF.t.to_le_bytes());
        header.extend_from_slice(&PIN_KDF.p.to_le_bytes());
        header.extend_from_slice(&salt);
        let kek = derive_key(pin, &salt, PIN_KDF)?;
        let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
        let ct = cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: key, aad: &header })
            .map_err(|_| VaultError::Format("pin"))?;
        let mut out = header;
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    pub fn pin_blob_outdated(blob: &[u8]) -> bool {
        blob.len() >= 4 && &blob[..4] == b"LKP1"
    }

    pub fn unwrap_with_pin(pin: &str, blob: &[u8]) -> Result<[u8; 32], VaultError> {
        let plain = if blob.len() >= 4 && &blob[..4] == b"LKP2" {
            let head = 4 + 12 + SALT_LEN;
            if blob.len() < head + NONCE_LEN + 16 {
                return Err(VaultError::Format("pin"));
            }
            let u = |i: usize| u32::from_le_bytes([blob[i], blob[i + 1], blob[i + 2], blob[i + 3]]);
            let k = KdfParams { m_kib: u(4), t: u(8), p: u(12) };
            if k.m_kib < PIN_KDF.m_kib || k.m_kib > 1024 * 1024 || k.t == 0 || k.t > 16 || k.p == 0 || k.p > 8 {
                return Err(VaultError::Format("pin kdf"));
            }
            let salt = &blob[16..head];
            let nonce = &blob[head..head + NONCE_LEN];
            let ct = &blob[head + NONCE_LEN..];
            let kek = derive_key(pin, salt, k)?;
            let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
            cipher
                .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad: &blob[..head] })
                .map_err(|_| VaultError::BadPasswordOrCorrupt)?
        } else {
            if blob.len() < 4 + SALT_LEN + NONCE_LEN + 16 || &blob[..4] != b"LKP1" {
                return Err(VaultError::Format("pin"));
            }
            let salt = &blob[4..4 + SALT_LEN];
            let nonce = &blob[4 + SALT_LEN..4 + SALT_LEN + NONCE_LEN];
            let ct = &blob[4 + SALT_LEN + NONCE_LEN..];
            let kek = derive_key(pin, salt, FAST_RECOVERY_KDF)?;
            let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
            cipher
                .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad: b"LKP1" })
                .map_err(|_| VaultError::BadPasswordOrCorrupt)?
        };
        let plain = Zeroizing::new(plain);
        if plain.len() != 32 {
            return Err(VaultError::Format("pin"));
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&plain);
        Ok(key)
    }

    #[cfg(test)]
    fn wrap_with_pin_legacy(pin: &str, key: &[u8; 32]) -> Result<Vec<u8>, VaultError> {
        let mut salt = [0u8; SALT_LEN];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        let mut nonce = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let kek = derive_key(pin, &salt, FAST_RECOVERY_KDF)?;
        let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
        let ct = cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: key, aad: b"LKP1" })
            .map_err(|_| VaultError::Format("pin"))?;
        let mut out = Vec::new();
        out.extend_from_slice(b"LKP1");
        out.extend_from_slice(&salt);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    pub fn save(&self, path: &Path) -> Result<(), VaultError> {
        let bytes = self.encrypt()?;
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("bin.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn change_password(&mut self, password: &str) -> Result<(), VaultError> {
        let mut salt = [0u8; SALT_LEN];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        self.key = derive_key(password, &salt, self.kdf)?;
        self.salt = salt;
        Ok(())
    }

    pub fn write_recovery(&self, secret: &[u8], pin: &str, path: &Path) -> Result<(), VaultError> {
        let material = recovery_material(secret, pin);
        let key = derive_key(&material, &self.salt, FAST_RECOVERY_KDF)?;
        let mut nonce = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let mut header = Vec::new();
        header.extend_from_slice(b"LKR1");
        header.extend_from_slice(&FAST_RECOVERY_KDF.m_kib.to_le_bytes());
        header.extend_from_slice(&FAST_RECOVERY_KDF.t.to_le_bytes());
        header.extend_from_slice(&FAST_RECOVERY_KDF.p.to_le_bytes());
        header.extend_from_slice(&self.salt);
        header.extend_from_slice(&nonce);
        let plain = Zeroizing::new(serde_json::to_vec(&self.data).map_err(|_| VaultError::Format("serialize"))?);
        let cipher = XChaCha20Poly1305::new(key.as_ref().into());
        let ct = cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad: &header })
            .map_err(|_| VaultError::Format("encrypt"))?;
        header.extend_from_slice(&ct);
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, header)?;
        Ok(())
    }

    pub fn open_recovery(secret: &[u8], pin: &str, path: &Path) -> Result<Vault, VaultError> {
        let bytes = std::fs::read(path)?;
        if bytes.len() < HEADER_LEN + 16 || &bytes[..4] != b"LKR1" {
            return Err(VaultError::Format("header"));
        }
        let u = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let kdf = KdfParams { m_kib: u(4), t: u(8), p: u(12) };
        let mut salt = [0u8; SALT_LEN];
        salt.copy_from_slice(&bytes[16..16 + SALT_LEN]);
        let nonce = &bytes[16 + SALT_LEN..HEADER_LEN];
        let material = recovery_material(secret, pin);
        let key = derive_key(&material, &salt, kdf)?;
        let cipher = XChaCha20Poly1305::new(key.as_ref().into());
        let plain = Zeroizing::new(
            cipher
                .decrypt(XNonce::from_slice(nonce), Payload { msg: &bytes[HEADER_LEN..], aad: &bytes[..HEADER_LEN] })
                .map_err(|_| VaultError::BadPasswordOrCorrupt)?,
        );
        let data: VaultData = serde_json::from_slice(&plain).map_err(|_| VaultError::Format("payload"))?;
        Ok(Vault { key, salt, kdf, data })
    }
}

fn recovery_material(secret: &[u8], pin: &str) -> String {
    let mut s = String::new();
    for b in secret {
        s.push_str(&format!("{b:02x}"));
    }
    s.push(':');
    s.push_str(pin);
    s
}

const FAST_RECOVERY_KDF: KdfParams = KdfParams { m_kib: 8 * 1024, t: 2, p: 1 };
const PIN_KDF: KdfParams = KdfParams { m_kib: 64 * 1024, t: 4, p: 1 };

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vault({:?})", self.data)
    }
}

#[cfg(test)]
mod multi_tests {
    use super::*;

    #[test]
    fn rejects_out_of_range_kdf_params() {
        let mut bad = vec![0u8; HEADER_LEN + 16];
        bad[..4].copy_from_slice(MAGIC);
        bad[4..8].copy_from_slice(&(2 * 1024 * 1024u32).to_le_bytes());
        bad[8..12].copy_from_slice(&3u32.to_le_bytes());
        bad[12..16].copy_from_slice(&1u32.to_le_bytes());
        assert!(matches!(Vault::decrypt(&bad, "password"), Err(VaultError::Format("kdf params"))));
        bad[4..8].copy_from_slice(&(64 * 1024u32).to_le_bytes());
        bad[8..12].copy_from_slice(&99u32.to_le_bytes());
        assert!(matches!(Vault::decrypt(&bad, "password"), Err(VaultError::Format("kdf params"))));
        bad[8..12].copy_from_slice(&3u32.to_le_bytes());
        bad[12..16].copy_from_slice(&0u32.to_le_bytes());
        assert!(matches!(Vault::decrypt(&bad, "password"), Err(VaultError::Format("kdf params"))));
    }

    #[test]
    fn pin_wrap_new_and_legacy() {
        let key = [7u8; 32];
        let fresh = Vault::wrap_with_pin("4821", &key).unwrap();
        assert!(!Vault::pin_blob_outdated(&fresh));
        assert_eq!(Vault::unwrap_with_pin("4821", &fresh).unwrap(), key);
        assert!(Vault::unwrap_with_pin("4822", &fresh).is_err());
        let old = Vault::wrap_with_pin_legacy("4821", &key).unwrap();
        assert!(Vault::pin_blob_outdated(&old));
        assert_eq!(Vault::unwrap_with_pin("4821", &old).unwrap(), key);
        assert!(Vault::unwrap_with_pin("0000", &old).is_err());
    }

    #[test]
    fn several_apps_and_sites() {
        let mut l = Login::default();
        l.app_match = clean_apps("Telegram, chrome; telegram");
        l.domain = clean_domains("https://www.mail.example.com/x, example.org\nmail.example.com");
        assert_eq!(l.app_match, "Telegram, chrome");
        assert_eq!(l.domain, "mail.example.com, example.org");
        assert!(l.matches_app("C:\\Apps\\Telegram.exe"));
        assert!(l.matches_app("chrome.exe"));
        assert!(!l.matches_app("firefox.exe"));
        assert!(l.matches_domain("login.example.org"));
        assert!(l.matches_domain("mail.example.com"));
        assert!(!l.matches_domain("example.net"));
        assert_eq!(l.rank(Some("chrome.exe"), None, Some("example.org")), 2);
        assert_eq!(l.rank(Some("chrome.exe"), None, Some("example.net")), 0);
    }
}
