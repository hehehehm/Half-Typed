const ALPHA: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn generate_secret() -> [u8; 16] {
    let v = layout_keeper_core::vault::random_bytes(16);
    let mut b = [0u8; 16];
    b.copy_from_slice(&v);
    b
}

pub fn generate_totp_secret() -> [u8; 20] {
    let v = layout_keeper_core::vault::random_bytes(20);
    let mut b = [0u8; 20];
    b.copy_from_slice(&v);
    b
}

pub fn encode_paper(secret: &[u8]) -> String {
    let mut raw = secret.to_vec();
    raw.push(checksum(secret));
    let b32 = encode_b32(&raw);
    let mut out = String::new();
    for (i, c) in b32.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        out.push(c);
    }
    out
}

pub fn decode_paper(s: &str) -> Result<Vec<u8>, &'static str> {
    let compact: String = s.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect();
    let bytes = decode_b32(&compact).ok_or("неверный код")?;
    if bytes.len() < 2 {
        return Err("неверный код");
    }
    let (body, cs) = bytes.split_at(bytes.len() - 1);
    if checksum(body) != cs[0] {
        return Err("ошибка контрольной суммы");
    }
    Ok(body.to_vec())
}

fn checksum(data: &[u8]) -> u8 {
    let mut c: u16 = 0xA5;
    for (i, b) in data.iter().enumerate() {
        c = c.wrapping_add((*b as u16).wrapping_mul((i as u16) + 13));
        c ^= (*b as u16) << ((i % 5) as u16);
    }
    (c ^ (c >> 8)) as u8
}

fn encode_b32(data: &[u8]) -> String {
    let mut out = String::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for &b in data {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHA[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHA[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn decode_b32(s: &str) -> Option<Vec<u8>> {
    let mut acc: u32 = 0;
    let mut bits = 0;
    let mut out = Vec::new();
    for c in s.chars() {
        let u = c.to_ascii_uppercase() as u8;
        let v = ALPHA.iter().position(|&a| a == u)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

pub fn encode_totp_secret(secret: &[u8]) -> String {
    encode_b32(secret)
}

pub fn otpauth_url(secret_b32: &str) -> String {
    format!("otpauth://totp/Typed:vault?secret={secret_b32}&issuer=Typed&digits=6&period=30")
}

pub fn totp_now(secret: &[u8], unix: u64) -> String {
    let counter = unix / 30;
    let mut msg = [0u8; 8];
    msg.copy_from_slice(&counter.to_be_bytes());
    let mac = hmac_sha1(secret, &msg);
    let off = (mac[19] & 0x0f) as usize;
    let bin = u32::from_be_bytes(mac[off..off + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", bin % 1_000_000)
}

pub fn totp_ok(secret: &[u8], code: &str, unix: u64) -> bool {
    let c: String = code.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if c.len() != 6 {
        return false;
    }
    for d in [0i64, -1, 1] {
        let t = unix as i64 + d * 30;
        if t >= 0 && totp_now(secret, t as u64) == c {
            return true;
        }
    }
    false
}

fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let h = sha1(key);
        k[..20].copy_from_slice(&h);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let ih = sha1(&inner);
    let mut outer = [0u8; 84];
    outer[..64].copy_from_slice(&opad);
    outer[64..].copy_from_slice(&ih);
    sha1(&outer)
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (data.len() as u64) * 8;
    let mut buf = data.to_vec();
    buf.push(0x80);
    while (buf.len() % 64) != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in buf.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = if i < 20 {
                ((b & c) | ((!b) & d), 0x5A827999)
            } else if i < 40 {
                (b ^ c ^ d, 0x6ED9EBA1)
            } else if i < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1BBCDC)
            } else {
                (b ^ c ^ d, 0xCA62C1D6)
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

pub fn rec_path_next_to(vault: &std::path::Path) -> std::path::PathBuf {
    vault.with_extension("rec")
}

pub const KEY_FILE_NAME: &str = "Typed-ключ.rec";
pub const CODE_FILE_NAME: &str = "Typed-код.txt";

pub fn write_code(key_path: &std::path::Path, paper: &str) -> std::io::Result<()> {
    if let Some(dir) = key_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(key_path.with_file_name(CODE_FILE_NAME), paper)
}

pub fn read_code_near(key_path: &std::path::Path) -> Option<String> {
    let s = std::fs::read_to_string(key_path.with_file_name(CODE_FILE_NAME)).ok()?;
    let t = s.trim().to_string();
    (!t.is_empty()).then_some(t)
}

pub fn resolve_key(picked: &std::path::Path) -> std::path::PathBuf {
    if picked.is_dir() {
        picked.join(KEY_FILE_NAME)
    } else {
        picked.to_path_buf()
    }
}
