import hashlib
import random
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "crates" / "core"
DATA = CORE / "tests" / "data"
OUT = DATA / "bench"
SEED = 20261130

PAIRS = list(zip("`qwertyuiop[]asdfghjkl;'zxcvbnm,./", "ёйцукенгшщзхъфывапролджэячсмитьбю.")) + list(
    zip('~QWERTYUIOP{}ASDFGHJKL:"ZXCVBNM<>?', "ЁЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮ,")
) + [("@", '"'), ("#", "№"), ("$", ";"), ("^", ":"), ("&", "?")]
EN_TO_RU = {}
RU_TO_EN = {}
for a, b in PAIRS:
    EN_TO_RU.setdefault(a, b)
    RU_TO_EN.setdefault(b, a)

RU_ROWS = ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"]
EN_ROWS = ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
WORD = re.compile(r"[A-Za-zА-Яа-яЁё]+")
CYR = re.compile(r"[А-Яа-яЁё]")
LAT = re.compile(r"[A-Za-z]")
SLANG = ("бля", "сук", "пизд", "нахуй", "нахуя", "хуе", "хуй", "охуе", "заеб", "мудак", "гандон", "короче", "норм", "пофикс", "ок,", "ок ")
CODE = re.compile(r"https?://|[\\/][\w.]|\w\.(rs|exe|bin|lock|md|gitignore|com|org)\b|--|&&|_|=|@\w|\d")


def us_key_ru(c):
    if c in RU_TO_EN:
        return RU_TO_EN[c]
    if c not in EN_TO_RU and c.isascii() and (c.isprintable()):
        return c
    return None


def type_in_wrong_layout(text, lang):
    out = []
    for c in text:
        if lang == "ru":
            k = us_key_ru(c)
            out.append(k if k is not None else c)
        else:
            out.append(EN_TO_RU.get(c, c) if c.isascii() else c)
    return "".join(out)


def neighbours(c, lang):
    rows = RU_ROWS if lang == "ru" else EN_ROWS
    for r, row in enumerate(rows):
        p = row.find(c)
        if p < 0:
            continue
        res = []
        for dr, dc in [(0, -1), (0, 1), (1, -1), (1, 0), (-1, 0), (-1, 1)]:
            rr, cc = r + dr, p + dc
            if 0 <= rr < len(rows) and 0 <= cc < len(rows[rr]):
                res.append(rows[rr][cc])
        return res
    return []


def recase(src, dst):
    if src.isupper() and len(src) > 1:
        return dst.upper()
    if src[:1].isupper():
        return dst[:1].upper() + dst[1:]
    return dst


def slip(word, lang, rng, ops):
    w = list(word.lower())
    n = len(w)
    for _ in range(20):
        op = rng.choice(ops)
        i = rng.randrange(1, n) if n > 1 else 0
        v = w[:]
        if op == "sub":
            nb = neighbours(v[i], lang)
            if not nb:
                continue
            v[i] = rng.choice(nb)
        elif op == "swap":
            if i + 1 >= n or v[i] == v[i + 1]:
                continue
            v[i], v[i + 1] = v[i + 1], v[i]
        elif op == "del":
            if n < 3:
                continue
            del v[i]
        elif op == "ins":
            nb = neighbours(v[i], lang)
            if not nb:
                continue
            v.insert(i + rng.randrange(2), rng.choice(nb))
        elif op == "dup":
            v.insert(i, v[i])
        t = "".join(v)
        if t != word.lower():
            return recase(word, t), op
    return None, None


def read_lines(path):
    return [l.strip() for l in path.read_text(encoding="utf-8").splitlines() if l.strip() and not l.lstrip().startswith("#")]


def ranked(lang):
    return set(read_lines(CORE / "data" / f"{lang}.txt"))


def usable(s, lang):
    if re.search(r"\d", s) or len(s) > 120:
        return False
    words = WORD.findall(s)
    if not 3 <= len(words) <= 14:
        return False
    other = LAT if lang == "ru" else CYR
    return not other.search(s)


def has_name(s, lang):
    ws = list(WORD.finditer(s))
    for m in ws[1:]:
        w = m.group(0)
        before = s[: m.start()].rstrip()
        if before.endswith((".", "!", "?", "«", '"', "—", ":")):
            continue
        if w[:1].isupper() and not (lang == "en" and w == "I"):
            return True
    return False


def rare_words(s, rank):
    return [w for w in WORD.findall(s) if w.islower() and len(w) >= 4 and w not in rank]


def pick_word(s, rng, minlen, maxlen):
    cands = []
    for k, m in enumerate(WORD.finditer(s)):
        w = m.group(0)
        if not minlen <= len(w) <= maxlen:
            continue
        a, b = m.start(), m.end()
        if a > 0 and s[a - 1] in "-'’":
            continue
        if b < len(s) and s[b] in "-'’":
            continue
        if k > 0 and w[:1].isupper():
            continue
        if w.isupper() and len(w) > 1:
            continue
        cands.append(m)
    return rng.choice(cands) if cands else None


def from_word(s, m, lang):
    return s[: m.start()] + type_in_wrong_layout(s[m.start():], lang)


class Bench:
    def __init__(self):
        self.rows = []

    def add(self, category, lang, origin, source, inp, exp):
        if "\t" in inp or "\t" in exp or "\n" in inp or "\n" in exp:
            return
        self.rows.append((category, lang, origin, source, inp, exp))


def corpus_part(b, lang, rng):
    path = DATA / f"heldout_{lang}.txt"
    src = f"tests/data/heldout_{lang}.txt"
    rank = ranked(lang)
    lines = [(i + 1, s) for i, s in enumerate(read_lines(path)) if usable(s, lang)]
    rng.shuffle(lines)
    names = [x for x in lines if has_name(x[1], lang)]
    rare = [x for x in lines if not has_name(x[1], lang) and rare_words(x[1], rank)]
    used = set()
    for cat, pool, n in (("keep_name", names, 150), ("keep_rare", rare, 150)):
        k = 0
        for ln, s in pool:
            if k >= n or ln in used:
                continue
            used.add(ln)
            b.add(cat, lang, "corpus", f"{src}:{ln}", s, s)
            k += 1
    plain = [x for x in lines if x[0] not in used and not has_name(x[1], lang)]
    k = 0
    for ln, s in plain:
        if k >= 250:
            break
        used.add(ln)
        b.add("keep_plain", lang, "corpus", f"{src}:{ln}", s, s)
        k += 1
    rest = [x for x in lines if x[0] not in used]
    it = iter(rest)

    def take(n, make):
        k = 0
        for ln, s in it:
            if k >= n:
                break
            r = make(s)
            if r is None:
                continue
            cat, inp, how = r
            if inp == s:
                continue
            b.add(cat, lang, "synthetic", f"{src}:{ln} {how}", inp, s)
            k += 1

    take(100, lambda s: ("layout_phrase", type_in_wrong_layout(s, lang), "layout:all"))

    def tail(s):
        ws = list(WORD.finditer(s))
        if len(ws) < 3:
            return None
        m = ws[rng.randrange(1, len(ws))]
        if s[m.start() - 1:m.start()] in "-'’":
            return None
        return "layout_tail", from_word(s, m, lang), f"layout:from={m.group(0)}"

    take(150, tail)

    def typo(s):
        m = pick_word(s, rng, 5, 30)
        if m is None:
            return None
        t, op = slip(m.group(0), lang, rng, ["sub", "sub", "swap", "del", "ins", "dup"])
        if t is None:
            return None
        return "typo", s[: m.start()] + t + s[m.end():], f"typo:{op}:{m.group(0)}"

    take(300, typo)

    def short_typo(s):
        m = pick_word(s, rng, 2, 4)
        if m is None:
            return None
        t, op = slip(m.group(0), lang, rng, ["sub", "sub", "swap", "ins", "dup", "del"])
        if t is None:
            return None
        return "short", s[: m.start()] + t + s[m.end():], f"short:typo:{op}:{m.group(0)}"

    take(120, short_typo)

    def short_layout(s):
        m = pick_word(s, rng, 2, 4)
        if m is None:
            return None
        return "short", from_word(s, m, lang), f"short:layout:from={m.group(0)}"

    take(80, short_layout)


def chat_part(b):
    path = DATA / "typist_chat.txt"
    section = ""
    for ln, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        s = raw.strip()
        if s.startswith("# ---"):
            section = s
            continue
        if not s or s.startswith("#"):
            continue
        low = s.lower()
        cyr, lat = bool(CYR.search(s)), bool(LAT.search(s))
        lang = "mixed" if cyr and lat else ("ru" if cyr else "en")
        if CODE.search(s):
            cat = "keep_code_url"
        elif any(x in low + " " for x in SLANG):
            cat = "keep_slang"
        elif cyr and lat:
            cat = "keep_mixed"
        else:
            cat = "keep_chat"
        b.add(cat, lang, "curated", f"tests/data/typist_chat.txt:{ln}", s, s)


def failures_part(b):
    path = DATA / "typist_real_failures.txt"
    for ln, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        s = raw.strip()
        if not s or s.startswith("#"):
            continue
        p = [x.strip() for x in s.split("\t")]
        if len(p) < 3 or not p[1] or not p[2]:
            continue
        lang = "ru" if CYR.search(p[2]) else "en"
        cat = "keep_regress" if p[1] == p[2] else "fix_regress"
        b.add(cat, lang, "curated", f"tests/data/typist_real_failures.txt:{ln}:{p[0]}", p[1], p[2])


def spelling_part(b):
    path = DATA / "typist_spelling.txt"
    for ln, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        s = raw.strip()
        if not s or s.startswith("#") or "\t" not in s:
            continue
        a, c = [x.strip() for x in s.split("\t", 1)]
        if a and c and a != c:
            b.add("spelling", "ru" if CYR.search(c) else "en", "curated", f"tests/data/typist_spelling.txt:{ln}", a, c)


KNOWN = [
    ("short", "провести уладит", "провести аудит", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "это мбыло давно", "это было давно", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "заню", "знаю", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "talkes", "talks", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "the amry", "the army", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "the issuse", "the issue", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "спесни", "с песни", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "кзамке", "к замке", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "иимя", "и имя", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "клавишь", "клавиш", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "опциаонльно", "опционально", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "definatly", "definitely", "docs/dev/KNOWN_ISSUES.md"),
    ("fix_known", "йстройства", "устройства", "docs/dev/DECISIONS.md"),
    ("fix_known", "лишного", "лишнего", "docs/dev/DECISIONS.md"),
    ("fix_known", "я бы хотл", "я бы хотел", "README.md"),
    ("fix_known", "со мпой", "со мной", "README.md"),
    ("keep_known", "законодательства рф", "законодательства рф", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "acf fiorentina", "acf fiorentina", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "add ons", "add ons", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "абу бакр", "абу бакр", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "Bizon", "Bizon", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "hellobworld", "hellobworld", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "her", "her", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "бедки", "бедки", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "gramotey", "gramotey", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "t b", "t b", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "f a", "f a", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "kbps", "kbps", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "иуде", "иуде", "docs/dev/KNOWN_ISSUES.md"),
    ("keep_known", "Нельсон Мандела", "Нельсон Мандела", "README.md"),
    ("keep_known", "Ален Делон", "Ален Делон", "README.md"),
    ("keep_known", "Владимир Зеленский", "Владимир Зеленский", "README.md"),
    ("keep_known", "скидывать", "скидывать", "README.md"),
    ("keep_known", "скидываешь", "скидываешь", "README.md"),
    ("keep_known", "скидывавшимися", "скидывавшимися", "README.md"),
]


def known_part(b):
    for cat, inp, exp, src in KNOWN:
        lang = "ru" if CYR.search(exp) else "en"
        b.add(cat, lang, "curated", src, inp, exp)


def list_part(b, rng):
    for name, lang, n in (("en_brands", "en", 80), ("ru_brands", "ru", 80), ("en_tech", "en", 60)):
        words = [w for w in read_lines(CORE / "data" / f"{name}.txt") if WORD.fullmatch(w) and len(w) >= 4]
        for w in rng.sample(words, min(n, len(words))):
            b.add("keep_brand", lang, "list", f"data/{name}.txt", w, w)


def main():
    rng = random.Random(SEED)
    b = Bench()
    for lang in ("ru", "en"):
        corpus_part(b, lang, rng)
    chat_part(b)
    failures_part(b)
    spelling_part(b)
    known_part(b)
    list_part(b, rng)
    seen = set()
    OUT.mkdir(parents=True, exist_ok=True)
    lines = ["id\tcategory\tlang\torigin\tsource\tinput\texpected"]
    n = 0
    for cat, lang, origin, src, inp, exp in b.rows:
        key = (inp, exp)
        if key in seen:
            continue
        seen.add(key)
        n += 1
        lines.append(f"b{n:05d}\t{cat}\t{lang}\t{origin}\t{src}\t{inp}\t{exp}")
    body = "\n".join(lines) + "\n"
    (OUT / "bench.tsv").write_text(body, encoding="utf-8")
    digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
    (OUT / "bench.sha256").write_text(f"{digest}  bench.tsv\n", encoding="utf-8")
    print(n, digest)


if __name__ == "__main__":
    sys.exit(main())
