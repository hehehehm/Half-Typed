use layout_keeper_core::vault::{Card, Login, VaultData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Bitwarden,
    KeePass,
    OnePassword,
    Browser,
    OtherCsv,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bitwarden => "Bitwarden",
            Self::KeePass => "KeePass",
            Self::OnePassword => "1Password",
            Self::Browser => "Браузер",
            Self::OtherCsv => "Другой CSV",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Bitwarden => "CSV, JSON без шифрования",
            Self::KeePass => "KDBX, CSV",
            Self::OnePassword => "CSV",
            Self::Browser => "CSV из Chrome, Edge, Firefox",
            Self::OtherCsv => "сопоставить столбцы вручную",
        }
    }
}

#[derive(Clone, Default)]
pub struct Preview {
    pub logins: Vec<Login>,
    pub cards: Vec<Card>,
    pub attachments: usize,
    pub totp_notes: usize,
    pub duplicates: usize,
    pub error: Option<String>,
}

impl Preview {
    pub fn total(&self) -> usize {
        self.logins.len() + self.cards.len()
    }
}

pub fn detect(path: &std::path::Path, head: &str) -> Format {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if name.ends_with(".kdbx") {
        return Format::KeePass;
    }
    if name.ends_with(".json") || head.trim_start().starts_with('{') || head.trim_start().starts_with('[') {
        return Format::Bitwarden;
    }
    let h = head.to_ascii_lowercase().replace('"', "");
    if h.contains("httprealm") || h.contains("formactionorigin") {
        return Format::Browser;
    }
    if h.contains("login_uri") || h.contains("login_username") || (h.contains("name") && h.contains("totp") && h.contains("username")) {
        return Format::Bitwarden;
    }
    if h.contains("title") && h.contains("username") && (h.contains("url") || h.contains("web site")) {
        if h.contains("group") || h.contains("kee") {
            return Format::KeePass;
        }
        if h.contains("type") && h.contains("password") {
            return Format::OnePassword;
        }
    }
    if h.contains("name,url,username,password") || h.contains("url,username,password") {
        return Format::Browser;
    }
    Format::OtherCsv
}

pub fn parse_file(path: &std::path::Path, password: &str, existing: &VaultData) -> Preview {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            let mut p = Preview::default();
            p.error = Some(e.to_string());
            return p;
        }
    };
    let kdbx = path.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("kdbx")).unwrap_or(false)
        || (bytes.len() >= 8 && bytes[0..4] == [0x03, 0xD9, 0xA2, 0x9A] && bytes[4..8] == [0x67, 0xFB, 0x4B, 0xB5]);
    if kdbx {
        if password.is_empty() {
            let mut p = Preview::default();
            p.error = Some("Введите пароль базы KeePass.".into());
            return p;
        }
        return match super::kdbx::parse(&bytes, password) {
            Ok(mut p) => {
                p.duplicates = count_duplicates(&p, existing);
                p
            }
            Err(e) => {
                let mut p = Preview::default();
                p.error = Some(e);
                p
            }
        };
    }
    let data = String::from_utf8_lossy(&bytes);
    parse(path, &data, detect(path, &data), existing)
}

pub fn parse(path: &std::path::Path, data: &str, fmt: Format, existing: &VaultData) -> Preview {
    if path.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("kdbx")).unwrap_or(false) {
        return parse_file(path, "", existing);
    }
    let mut p = match fmt {
        Format::Bitwarden if data.trim_start().starts_with('{') || data.trim_start().starts_with('[') => parse_bitwarden_json(data),
        _ => parse_csv(data, fmt),
    };
    p.duplicates = count_duplicates(&p, existing);
    p
}

fn count_duplicates(p: &Preview, existing: &VaultData) -> usize {
    let mut n = 0;
    for l in &p.logins {
        if existing.logins.iter().any(|e| e.label == l.label && e.username == l.username) {
            n += 1;
        }
    }
    for c in &p.cards {
        let a = digits(&c.number);
        if existing.cards.iter().any(|e| digits(&e.number) == a && !a.is_empty()) {
            n += 1;
        }
    }
    n
}

fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn parse_bitwarden_json(data: &str) -> Preview {
    let mut p = Preview::default();
    let items = if let Some(i) = data.find("\"items\"") {
        let rest = &data[i + 7..];
        let start = match rest.find('[') {
            Some(s) => s,
            None => {
                p.error = Some("не найден список items".into());
                return p;
            }
        };
        extract_array(&rest[start..]).unwrap_or_default()
    } else if data.trim_start().starts_with('[') {
        extract_array(data.trim_start()).unwrap_or_default()
    } else {
        p.error = Some("ожидается JSON Bitwarden без шифрования".into());
        return p;
    };
    for item in items {
        if json_str(&item, "object").as_deref() == Some("item") || item.contains("\"login\"") || item.contains("\"card\"") {
            let typ = json_num(&item, "type").unwrap_or(0);
            let name = json_str(&item, "name").unwrap_or_default();
            let notes = json_str(&item, "notes").unwrap_or_default();
            if typ == 1 || item.contains("\"login\"") {
                let login_obj = json_obj(&item, "login").unwrap_or_default();
                let mut l = Login::default();
                l.label = name;
                l.username = json_str(&login_obj, "username").unwrap_or_default();
                l.password = json_str(&login_obj, "password").unwrap_or_default();
                l.notes = notes;
                l.domain = layout_keeper_core::vault::clean_domain(&json_str(&login_obj, "uri").unwrap_or_default());
                if let Some(totp) = json_str(&login_obj, "totp") {
                    if !totp.is_empty() {
                        append_totp(&mut l.notes, &totp);
                        p.totp_notes += 1;
                    }
                }
                p.logins.push(l);
            } else if typ == 2 || item.contains("\"card\"") {
                let card_obj = json_obj(&item, "card").unwrap_or_default();
                let mut c = Card::default();
                c.label = name;
                c.number = json_str(&card_obj, "number").unwrap_or_default();
                c.expiry = format_exp(json_str(&card_obj, "expMonth"), json_str(&card_obj, "expYear"));
                c.holder = json_str(&card_obj, "cardholderName").unwrap_or_default();
                c.cvc = json_str(&card_obj, "code").unwrap_or_default();
                p.cards.push(c);
            }
            if item.contains("\"attachments\"") {
                p.attachments += json_array_len(&item, "attachments");
            }
        }
    }
    p
}

fn format_exp(m: Option<String>, y: Option<String>) -> String {
    match (m, y) {
        (Some(m), Some(y)) => {
            let y = y.trim();
            let y = if y.len() >= 2 { &y[y.len() - 2..] } else { y };
            format!("{m:0>2}/{y}")
        }
        _ => String::new(),
    }
}

fn append_totp(notes: &mut String, secret: &str) {
    if !notes.is_empty() && !notes.ends_with('\n') {
        notes.push('\n');
    }
    notes.push_str("секрет 2FA: ");
    notes.push_str(secret);
}

fn parse_csv(data: &str, fmt: Format) -> Preview {
    let mut p = Preview::default();
    let mut lines = data.lines();
    let Some(header) = lines.next() else { return p };
    let cols = split_csv(header);
    let lower: Vec<String> = cols.iter().map(|s| s.trim().to_ascii_lowercase()).collect();
    let idx = |names: &[&str]| -> Option<usize> { lower.iter().position(|c| names.iter().any(|n| c == n)) };
    let name_i = idx(&["name", "title", "имя", "название"]);
    let user_i = idx(&["username", "login_username", "user name", "login", "логин"]);
    let pass_i = idx(&["password", "login_password", "пароль"]);
    let url_i = idx(&["url", "login_uri", "web site", "website", "hostname"]);
    let notes_i = idx(&["notes", "note", "comments", "заметки"]);
    let totp_i = idx(&["totp", "otpauth", "2fa", "otp"]);
    let number_i = idx(&["number", "card number", "ccnumber"]);
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let cells = split_csv(line);
        let get = |i: Option<usize>| i.and_then(|i| cells.get(i)).cloned().unwrap_or_default();
        let number = get(number_i);
        if !number.is_empty() && digits(&number).len() >= 12 {
            let mut c = Card::default();
            c.label = get(name_i);
            c.number = number;
            p.cards.push(c);
            continue;
        }
        let url = get(url_i);
        if url.starts_with("chrome://") || url.starts_with("about:") {
            continue;
        }
        let mut l = Login::default();
        l.label = get(name_i);
        if l.label.is_empty() {
            l.label = layout_keeper_core::vault::clean_domain(&url);
        }
        if l.label.is_empty() {
            l.label = url.clone();
        }
        l.username = get(user_i);
        l.password = get(pass_i);
        l.notes = get(notes_i);
        l.domain = layout_keeper_core::vault::clean_domain(&get(url_i));
        let totp = get(totp_i);
        if !totp.is_empty() {
            append_totp(&mut l.notes, &totp);
            p.totp_notes += 1;
        }
        if l.label.is_empty() && l.username.is_empty() && l.password.is_empty() {
            continue;
        }
        let _ = fmt;
        p.logins.push(l);
    }
    p
}

fn split_csv(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if q && chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    q = !q;
                }
            }
            ',' if !q => {
                out.push(cur.clone());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn extract_array(s: &str) -> Option<Vec<String>> {
    let b = s.as_bytes();
    if b.first() != Some(&b'[') {
        return None;
    }
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut start = 1usize;
    let mut items = Vec::new();
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' | b'[' => {
                if depth == 1 && c == b'{' {
                    start = i;
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 1 {
                    items.push(s[start..=i].to_string());
                }
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    Some(items)
}

fn json_str(obj: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let i = obj.find(&pat)?;
    let mut r = obj[i + pat.len()..].trim_start().trim_start_matches(':').trim_start();
    if r.starts_with("null") {
        return None;
    }
    if !r.starts_with('"') {
        return None;
    }
    r = &r[1..];
    let mut out = String::new();
    let mut it = r.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            if let Some(n) = it.next() {
                out.push(match n {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    c => c,
                });
            }
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn json_num(obj: &str, key: &str) -> Option<i32> {
    let pat = format!("\"{key}\"");
    let i = obj.find(&pat)?;
    let r = obj[i + pat.len()..].trim_start().trim_start_matches(':').trim_start();
    let n: String = r.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    n.parse().ok()
}

fn json_obj(obj: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let i = obj.find(&pat)?;
    let r = obj[i + pat.len()..].trim_start().trim_start_matches(':').trim_start();
    if !r.starts_with('{') {
        return None;
    }
    let b = r.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            if esc { esc = false; } else if c == b'\\' { esc = true; } else if c == b'"' { in_str = false; }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(r[..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn json_array_len(obj: &str, key: &str) -> usize {
    let pat = format!("\"{key}\"");
    let Some(i) = obj.find(&pat) else { return 0 };
    let r = obj[i + pat.len()..].trim_start().trim_start_matches(':').trim_start();
    extract_array(r).map(|v| v.len()).unwrap_or(0)
}

pub fn merge_into(dest: &mut VaultData, preview: Preview) {
    for mut l in preview.logins {
        if dest.logins.iter().any(|e| e.label == l.label && e.username == l.username) {
            if !l.label.contains("(импорт)") {
                l.label = format!("{} (импорт)", l.label);
            }
        }
        dest.logins.push(l);
    }
    for mut c in preview.cards {
        let d = digits(&c.number);
        if dest.cards.iter().any(|e| digits(&e.number) == d && !d.is_empty()) {
            if !c.label.contains("(импорт)") {
                c.label = format!("{} (импорт)", c.label);
            }
        }
        dest.cards.push(c);
    }
}

pub fn shred_file(path: &std::path::Path) -> Result<(), String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    {
        let mut f = std::fs::OpenOptions::new().write(true).open(path).map_err(|e| e.to_string())?;
        use std::io::Write;
        let buf = vec![0u8; 8192];
        let mut left = len;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            left -= n as u64;
        }
        f.flush().map_err(|e| e.to_string())?;
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod firefox_tests {
    use super::*;

    const FF: &str = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timePasswordChanged\",\"timeLastUsed\"\n\"https://mail.example.com\",\"ann\",\"p,1\"\"x\",,\"https://mail.example.com\",\"{a}\",\"1\",\"1\",\"1\"\n\"chrome://FirefoxAccounts\",\"x\",\"y\",,,\"{b}\",\"1\",\"1\",\"1\"\n";

    #[test]
    fn firefox_csv_detected_and_parsed() {
        let path = std::path::Path::new("logins.csv");
        assert_eq!(detect(path, FF), Format::Browser);
        let p = parse_csv(FF, Format::Browser);
        assert_eq!(p.logins.len(), 1);
        let l = &p.logins[0];
        assert_eq!(l.label, "mail.example.com");
        assert_eq!(l.domain, "mail.example.com");
        assert_eq!(l.username, "ann");
        assert_eq!(l.password, "p,1\"x");
    }
}
