use crate::digest::{hmac_sha256, sha256, sha512};
use layout_keeper_core::vault::Login;
use super::import::Preview;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20::cipher::{KeyIvInit, StreamCipher};
use chacha20::ChaCha20;
use std::collections::HashMap;
use std::io::{Cursor, Read};

const SIG1: u32 = 0x9AA2_D903;
const SIG2: u32 = 0xB54B_FB67;
const CIPHER_CHACHA20: [u8; 16] = [
    0xD6, 0x03, 0x8A, 0x2B, 0x8B, 0x6F, 0x4C, 0xB5, 0xA5, 0x24, 0x33, 0x9A, 0x31, 0xDB, 0xB5, 0x9A,
];
const KDF_ARGON2D: [u8; 16] = [
    0xEF, 0x63, 0x6D, 0xDF, 0x8C, 0x29, 0x44, 0x4B, 0x91, 0xF7, 0xA9, 0xA4, 0x03, 0xE3, 0x0A, 0x0C,
];
const KDF_ARGON2ID: [u8; 16] = [
    0x9E, 0x29, 0x8B, 0x19, 0x56, 0xDB, 0x47, 0x73, 0xB2, 0x3D, 0xFC, 0x3E, 0xC6, 0xF0, 0xA1, 0xE6,
];

pub fn parse(data: &[u8], password: &str) -> Result<Preview, String> {
    if data.len() < 12 {
        return Err("файл слишком короткий для KDBX".into());
    }
    let sig1 = u32::from_le_bytes(data[0..4].try_into().unwrap());
    let sig2 = u32::from_le_bytes(data[4..8].try_into().unwrap());
    if sig1 != SIG1 || sig2 != SIG2 {
        return Err("это не файл KeePass (KDBX)".into());
    }
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    let major = (version >> 16) as u16;
    if major < 4 {
        return Err("нужен KDBX4 (KeePass 2.35 или новее). Экспортируйте CSV или сохраните базу в KDBX4.".into());
    }
    if major > 4 {
        return Err("версия KDBX новее 4 пока не читается.".into());
    }
    parse_kdbx4(data, password)
}

fn parse_kdbx4(data: &[u8], password: &str) -> Result<Preview, String> {
    let mut cur = Cursor::new(&data[12..]);
    let mut cipher = [0u8; 16];
    let mut compression = 0u32;
    let mut master_seed = Vec::new();
    let mut iv = Vec::new();
    let mut kdf = HashMap::new();
    loop {
        let typ = read_u8(&mut cur)?;
        let len = read_u32(&mut cur)? as usize;
        let mut val = vec![0u8; len];
        cur.read_exact(&mut val).map_err(|_| "обрезан заголовок KDBX")?;
        match typ {
            0 => break,
            2 => {
                if val.len() == 16 {
                    cipher.copy_from_slice(&val);
                }
            }
            3 => {
                if val.len() == 4 {
                    compression = u32::from_le_bytes(val.try_into().unwrap());
                }
            }
            4 => master_seed = val,
            7 => iv = val,
            11 => kdf = read_variant_map(&val)?,
            _ => {}
        }
    }
    let after_tlvs = 12 + cur.position() as usize;
    let header_hash_stored = read_n(&mut cur, 32)?;
    let header_hmac_stored = read_n(&mut cur, 32)?;
    let header_for_hash = data[..after_tlvs].to_vec();
    let kdf_uuid = kdf.get("$UUID").cloned().ok_or("в заголовке нет параметров KDF")?;
    let alg = if kdf_uuid.as_slice() == KDF_ARGON2ID {
        Algorithm::Argon2id
    } else if kdf_uuid.as_slice() == KDF_ARGON2D {
        Algorithm::Argon2d
    } else {
        return Err("поддерживается только KDF Argon2d или Argon2id (KDBX4).".into());
    };
    if cipher != CIPHER_CHACHA20 {
        return Err("поддерживается шифр ChaCha20 (стандарт KeePassXC / KDBX4). Сохраните базу с ChaCha20 или экспортируйте CSV.".into());
    }
    if iv.len() != 12 {
        return Err("неверный размер IV для ChaCha20".into());
    }
    if master_seed.len() != 32 {
        return Err("неверный размер MasterSeed".into());
    }
    let salt = kdf.get("S").cloned().ok_or("нет соли KDF")?;
    let iterations = read_u64_param(&kdf, "I")?;
    let memory = read_u64_param(&kdf, "M")?;
    let parallelism = read_u32_param(&kdf, "P")?.max(1);
    let version = kdf.get("V").and_then(|v| {
        if v.len() == 4 {
            Some(u32::from_le_bytes(v.as_slice().try_into().ok()?))
        } else {
            None
        }
    }).unwrap_or(0x13);
    let ver = if version == 0x10 { Version::V0x10 } else { Version::V0x13 };
    let m_kib = (memory / 1024).clamp(8, 4 * 1024 * 1024) as u32;
    let t = iterations.clamp(1, 100_000) as u32;
    let transformed = argon2_hash(alg, ver, m_kib, t, parallelism, password, &salt)?;
    let mut key_mat = Vec::with_capacity(64);
    key_mat.extend_from_slice(&master_seed);
    key_mat.extend_from_slice(&transformed);
    let cipher_key = sha256(&key_mat);
    let mut hmac_src = key_mat.clone();
    hmac_src.push(0x01);
    let hmac_key = sha512(&hmac_src);

    let computed_hash = sha256(&header_for_hash);
    if computed_hash.as_slice() != header_hash_stored.as_slice() {
        return Err("заголовок KDBX повреждён".into());
    }
    let mut header_hmac_key_src = [0xFFu8; 8].to_vec();
    header_hmac_key_src.extend_from_slice(&hmac_key);
    let header_hmac_key = sha512(&header_hmac_key_src);
    let computed_hmac = hmac_sha256(&header_hmac_key, &header_for_hash);
    if computed_hmac != header_hmac_stored.as_slice() {
        return Err("пароль не подходит или файл повреждён".into());
    }

    let mut ciphertext = Vec::new();
    let mut index: u64 = 0;
    loop {
        let block_hmac = read_n(&mut cur, 32)?;
        let size = read_u32(&mut cur)? as usize;
        let data = if size == 0 { Vec::new() } else { read_n(&mut cur, size)? };
        let mut idx = index.to_le_bytes().to_vec();
        let mut hmac_block_key_src = idx.clone();
        hmac_block_key_src.extend_from_slice(&hmac_key);
        let block_key = sha512(&hmac_block_key_src);
        let mut mac_data = idx;
        mac_data.extend_from_slice(&data);
        if hmac_sha256(&block_key, &mac_data) != block_hmac.as_slice() {
            return Err("пароль не подходит или файл повреждён".into());
        }
        if size == 0 {
            break;
        }
        ciphertext.extend_from_slice(&data);
        index += 1;
    }

    let mut plain = ciphertext;
    let mut stream = ChaCha20::new((&cipher_key).into(), (&iv[..]).into());
    stream.apply_keystream(&mut plain);
    if compression == 1 {
        plain = gunzip(&plain)?;
    } else if compression != 0 {
        return Err("неизвестный тип сжатия KDBX".into());
    }
    let (xml, stream_id, stream_key) = split_inner(&plain)?;
    let xml = if stream_id == 3 {
        unprotect_xml(&xml, &stream_key)?
    } else if stream_id == 0 {
        String::from_utf8(xml).map_err(|_| "XML не в UTF-8")?
    } else {
        return Err("внутренний поток Salsa20 не поддерживается; сохраните базу с ChaCha20.".into());
    };
    Ok(entries_from_xml(&xml))
}

fn argon2_hash(
    alg: Algorithm,
    ver: Version,
    m_kib: u32,
    t: u32,
    p: u32,
    password: &str,
    salt: &[u8],
) -> Result<[u8; 32], String> {
    let mut composite_src = Vec::new();
    composite_src.extend_from_slice(&sha256(password.as_bytes()));
    let composite = sha256(&composite_src);
    let params = Params::new(m_kib, t, p, Some(32)).map_err(|_| "параметры Argon2 недопустимы")?;
    let mut out = [0u8; 32];
    Argon2::new(alg, ver, params)
        .hash_password_into(&composite, salt, &mut out)
        .map_err(|_| "не удалось вычислить ключ Argon2")?;
    Ok(out)
}

fn gunzip(data: &[u8]) -> Result<Vec<u8>, String> {
    use flate2::read::GzDecoder;
    let mut d = GzDecoder::new(data);
    let mut out = Vec::new();
    d.read_to_end(&mut out).map_err(|_| "не удалось распаковать gzip")?;
    Ok(out)
}

fn split_inner(data: &[u8]) -> Result<(Vec<u8>, u32, Vec<u8>), String> {
    let mut cur = Cursor::new(data);
    let mut stream_id = 0u32;
    let mut stream_key = Vec::new();
    loop {
        let typ = read_u8(&mut cur)?;
        let len = read_u32(&mut cur)? as usize;
        let val = read_n(&mut cur, len)?;
        match typ {
            0 => break,
            1 => {
                if val.len() == 4 {
                    stream_id = u32::from_le_bytes(val.try_into().unwrap());
                }
            }
            2 => stream_key = val,
            _ => {}
        }
    }
    let pos = cur.position() as usize;
    Ok((data[pos..].to_vec(), stream_id, stream_key))
}

fn unprotect_xml(xml: &[u8], stream_key: &[u8]) -> Result<String, String> {
    let hashed = sha512(stream_key);
    let key: [u8; 32] = hashed[..32].try_into().unwrap();
    let nonce: [u8; 12] = hashed[32..44].try_into().unwrap();
    let mut cipher = ChaCha20::new((&key).into(), (&nonce).into());
    let text = String::from_utf8_lossy(xml);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_ref();
    while let Some(idx) = rest.find("Protected=\"True\"") {
        let start = idx;
        let before = &rest[..start];
        out.push_str(before);
        out.push_str("Protected=\"True\"");
        let after_attr = &rest[start + "Protected=\"True\"".len()..];
        let Some(gt) = after_attr.find('>') else {
            out.push_str(after_attr);
            return Ok(out);
        };
        out.push_str(&after_attr[..gt + 1]);
        let body = &after_attr[gt + 1..];
        let Some(end) = body.find('<') else {
            out.push_str(body);
            return Ok(out);
        };
        let b64 = body[..end].trim();
        let mut raw = decode_base64(b64).unwrap_or_default();
        if !raw.is_empty() {
            cipher.apply_keystream(&mut raw);
        }
        out.push_str(&escape_xml(&String::from_utf8_lossy(&raw)));
        rest = &body[end..];
    }
    out.push_str(rest);
    Ok(out)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn entries_from_xml(xml: &str) -> Preview {
    let xml = strip_history(xml);
    let mut p = Preview::default();
    let mut search = xml.as_str();
    while let Some(s) = search.find("<Entry>") {
        let after = &search[s + 7..];
        let Some(e) = after.find("</Entry>") else { break };
        let body = &after[..e];
        search = &after[e + 8..];
        if let Some(bin) = count_tag(body, "<Binary>") {
            p.attachments += bin;
        }
        let title = string_field(body, "Title");
        let user = string_field(body, "UserName");
        let pass = string_field(body, "Password");
        let notes = string_field(body, "Notes");
        let url = string_field(body, "URL");
        let mut totp = string_field(body, "TimeOtp-Secret-Base32");
        if totp.is_empty() {
            totp = string_field(body, "TimeOtp-Secret");
        }
        if totp.is_empty() {
            totp = string_field(body, "otp");
        }
        if title.is_empty() && user.is_empty() && pass.is_empty() && totp.is_empty() {
            continue;
        }
        let mut n = notes;
        if !url.is_empty() {
            if !n.is_empty() {
                n.push('\n');
            }
            n.push_str("URL: ");
            n.push_str(&url);
        }
        if !totp.is_empty() {
            if !n.is_empty() {
                n.push('\n');
            }
            n.push_str("секрет 2FA: ");
            n.push_str(&totp);
            p.totp_notes += 1;
        }
        p.logins.push(Login {
            label: if title.is_empty() { user.clone() } else { title },
            username: user,
            password: pass,
            notes: n,
            app_match: String::new(),
        });
    }
    p
}

fn strip_history(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(s) = rest.find("<History>") {
        out.push_str(&rest[..s]);
        match rest[s..].find("</History>") {
            Some(e) => rest = &rest[s + e + 10..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn count_tag(body: &str, tag: &str) -> Option<usize> {
    let n = body.matches(tag).count();
    if n == 0 { None } else { Some(n) }
}

fn string_field(body: &str, key: &str) -> String {
    let mut rest = body;
    let needle = format!("<Key>{}</Key>", key);
    while let Some(i) = rest.find(&needle) {
        let after = &rest[i + needle.len()..];
        if let Some(v) = after.find("<Value") {
            let vrest = &after[v + 6..];
            if let Some(gt) = vrest.find('>') {
                let content = &vrest[gt + 1..];
                if let Some(end) = content.find("</Value>") {
                    return unescape_xml(content[..end].trim());
                }
            }
        }
        rest = after;
    }
    String::new()
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").replace("&quot;", "\"").replace("&apos;", "'")
}

fn read_variant_map(data: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut cur = Cursor::new(data);
    let _ver = read_u16(&mut cur)?;
    let mut map = HashMap::new();
    loop {
        let typ = read_u8(&mut cur)?;
        if typ == 0 {
            break;
        }
        let nlen = read_u32(&mut cur)? as usize;
        let name = read_n(&mut cur, nlen)?;
        let vlen = read_u32(&mut cur)? as usize;
        let val = read_n(&mut cur, vlen)?;
        let key = String::from_utf8_lossy(&name).into_owned();
        map.insert(key, val);
    }
    Ok(map)
}

fn read_u64_param(map: &HashMap<String, Vec<u8>>, k: &str) -> Result<u64, String> {
    let v = map.get(k).ok_or_else(|| format!("нет параметра KDF {k}"))?;
    if v.len() == 8 {
        Ok(u64::from_le_bytes(v.as_slice().try_into().unwrap()))
    } else if v.len() == 4 {
        Ok(u32::from_le_bytes(v.as_slice().try_into().unwrap()) as u64)
    } else {
        Err(format!("неверный размер параметра KDF {k}"))
    }
}

fn read_u32_param(map: &HashMap<String, Vec<u8>>, k: &str) -> Result<u32, String> {
    let v = map.get(k).ok_or_else(|| format!("нет параметра KDF {k}"))?;
    if v.len() == 4 {
        Ok(u32::from_le_bytes(v.as_slice().try_into().unwrap()))
    } else if v.len() == 8 {
        Ok(u64::from_le_bytes(v.as_slice().try_into().unwrap()) as u32)
    } else {
        Err(format!("неверный размер параметра KDF {k}"))
    }
}

fn read_u8(cur: &mut Cursor<&[u8]>) -> Result<u8, String> {
    let mut b = [0u8; 1];
    cur.read_exact(&mut b).map_err(|_| "обрезан файл KDBX")?;
    Ok(b[0])
}

fn read_u16(cur: &mut Cursor<&[u8]>) -> Result<u16, String> {
    let mut b = [0u8; 2];
    cur.read_exact(&mut b).map_err(|_| "обрезан файл KDBX")?;
    Ok(u16::from_le_bytes(b))
}

fn read_u32(cur: &mut Cursor<&[u8]>) -> Result<u32, String> {
    let mut b = [0u8; 4];
    cur.read_exact(&mut b).map_err(|_| "обрезан файл KDBX")?;
    Ok(u32::from_le_bytes(b))
}

fn read_n(cur: &mut Cursor<&[u8]>, n: usize) -> Result<Vec<u8>, String> {
    let mut v = vec![0u8; n];
    cur.read_exact(&mut v).map_err(|_| "обрезан файл KDBX")?;
    Ok(v)
}

fn decode_base64(s: &str) -> Option<Vec<u8>> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut inv = [0xffu8; 256];
    for (i, &c) in table.iter().enumerate() {
        inv[c as usize] = i as u8;
    }
    let mut acc = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for b in s.bytes() {
        if b == b'=' {
            break;
        }
        let v = inv[b as usize];
        if v == 0xff {
            return None;
        }
        acc = (acc << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_kdbx() {
        assert!(parse(b"not a database", "x").is_err());
    }

    #[test]
    fn xml_entries_and_totp() {
        let xml = r#"<KeePassFile><Root><Group>
        <Entry>
            <String><Key>Title</Key><Value>Mail</Value></String>
            <String><Key>UserName</Key><Value>a@b.c</Value></String>
            <String><Key>Password</Key><Value>s3cret</Value></String>
            <String><Key>URL</Key><Value>https://mail.example</Value></String>
            <String><Key>TimeOtp-Secret-Base32</Key><Value>MFRGGZDF</Value></String>
        </Entry>
        <Entry>
            <History>
            <Entry>
                <String><Key>Title</Key><Value>old</Value></String>
            </Entry>
            </History>
        </Entry>
        </Group></Root></KeePassFile>"#;
        let p = entries_from_xml(xml);
        assert_eq!(p.logins.len(), 1);
        assert_eq!(p.logins[0].label, "Mail");
        assert_eq!(p.logins[0].username, "a@b.c");
        assert_eq!(p.logins[0].password, "s3cret");
        assert!(p.logins[0].notes.contains("https://mail.example"));
        assert!(p.logins[0].notes.contains("секрет 2FA: MFRGGZDF"));
        assert_eq!(p.totp_notes, 1);
    }
}
