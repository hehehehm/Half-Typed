import hashlib
import json
import random
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_bench import type_in_wrong_layout

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates" / "core" / "tests" / "data" / "bench"
SEED = 20261201
SRC = Path(sys.argv[1])
FILES = {
    "GitHubTypoCorpusRu_test.json": "keep_tech",
    "RUSpellRU_test.json": "keep_social",
    "MultidomainGold_social_media_test.json": "keep_web",
    "MultidomainGold_web_test.json": "keep_web",
}
QUOTA = {"keep_tech": 400, "keep_social": 400, "keep_web": 300}
CYR = re.compile(r"[А-Яа-яЁё]")
HOMOGLYPH = re.compile(r"[А-Яа-яЁё][A-Za-z]|[A-Za-z][А-Яа-яЁё]")
LAT = re.compile(r"[A-Za-z]")
LAT_WORD = re.compile(r"(?:(?<=\s)|^)([A-Za-z]{2,12})[,.!?:;]?(?=\s|$)")
CYR_WORD = re.compile(r"(?:(?<=\s)|^)([А-Яа-яЁё]{2,12})[,.!?:;]?(?=\s|$)")

RU_ABBR = "РФ рф США сша МВД ФСБ ГИБДД ВУЗ вуз ЖКХ ООО ИП НДС ЕГЭ ОГЭ СНГ ЦБ МГУ СПб спб мск ТЦ ДТП ПК пк ЛС лс дз кмк имхо хз мб пж спс ок норм чел тг вк ржд МФЦ ПФР НДФЛ ИНН СНИЛС жд СССР ЕС ООН НАТО МИД ГОСТ ТЗ КПИ ИИ нн РБ ЧП ЗП зп ТВ тв ОС ПО".split()
EN_ABBR = "API api SQL sql URL url PDF pdf CSV csv json yaml http https tcp udp ssh git npm pip vim ls cd rm mv cp ok OK lol omg btw imo tbh fyi asap etc vs kbps mbps GHz cpu gpu ram ssd usb hdmi wifi iOS mac UX UI QA CI PR MR WIP TODO ETA FAQ CEO CTO HR PM id uid uuid JWT TLS DNS IP VPN AWS GCP env tmp src dst lib bin dev prod repo regex cron sudo grep awk sed curl wget".split()
RU_FRAMES = ["проверь {} ещё раз", "в {} всё нормально", "{} уже поменяли", "скинь {} в чат", "у меня {} не работает", "{}"]
EN_FRAMES = ["check the {} again", "the {} is down", "{} works now", "{}"]


DATA = ROOT / "crates" / "core" / "data"


def known(lang):
    out = set()
    for f in (f"{lang}.txt", f"{lang}_extra.txt", f"{lang}_brands.txt") + (("en_tech.txt",) if lang == "en" else ()):
        for l in (DATA / f).read_text(encoding="utf-8").splitlines():
            if l.strip() and not l.startswith("#"):
                out.add(l.strip().lower().replace("ё", "е"))
    return out


def natural(w):
    return w.islower() or w.isupper() or (w[0].isupper() and w[1:].islower())


def clean(s):
    s = s.replace("\ufeff", "").replace("\t", " ").strip()
    return re.sub(r"\s+", " ", s)


def lines_of(path):
    out = []
    for l in path.read_text(encoding="utf-8").splitlines():
        if not l.strip():
            continue
        r = json.loads(l)
        for part in re.split(r"\n+", r["correction"]):
            part = clean(part)
            if 10 <= len(part) <= 160 and CYR.search(part) and not HOMOGLYPH.search(part):
                out.append(part)
    return out


def main():
    rng = random.Random(SEED)
    rows = []
    pools = {}
    for name, cat in FILES.items():
        for i, s in enumerate(lines_of(SRC / name)):
            pools.setdefault(cat, []).append((f"{name}:{i}", s))
    picked = {}
    for cat, pool in pools.items():
        uniq = list(dict.fromkeys(s for _, s in pool))
        src_of = {}
        for src, s in pool:
            src_of.setdefault(s, src)
        mixed = [s for s in uniq if LAT.search(s)]
        rest = [s for s in uniq if not LAT.search(s)]
        rng.shuffle(mixed)
        rng.shuffle(rest)
        q = QUOTA[cat]
        take = mixed[: q // 2] + rest
        take = take[:q]
        picked[cat] = [(src_of[s], s) for s in take]
        for src, s in picked[cat]:
            rows.append((cat, "mixed" if LAT.search(s) else "ru", "corpus", "ai-forever/spellcheck_benchmark " + src, s, s))
    for words, frames, lang in ((RU_ABBR, RU_FRAMES, "ru"), (EN_ABBR, EN_FRAMES, "en")):
        for w in words:
            rows.append(("keep_abbr", lang, "curated", "tools/bench/build_bench_v2.py alone", w, w))
            f = rng.choice(frames[:-1])
            rows.append(("keep_abbr", "mixed" if (lang == "en") == bool(CYR.search(f)) else lang, "curated", "tools/bench/build_bench_v2.py frame", f.format(w), f.format(w)))
    tech = [x for cat in ("keep_tech", "keep_social", "keep_web") for x in picked[cat]]
    for kind, pat, wl in (("layout_word", LAT_WORD, "en"), ("layout_word", CYR_WORD, "ru")):
        cands = []
        vocab = known(wl)
        for src, s in tech:
            ms = list(pat.finditer(s))
            for m in ms:
                if m.group(1).lower().replace("ё", "е") not in vocab or not natural(m.group(1)):
                    continue
                cands.append((src, s, m))
        rng.shuffle(cands)
        short = [c for c in cands if len(c[2].group(1)) <= 4]
        long = [c for c in cands if len(c[2].group(1)) > 4]
        for src, s, m in short[:100] + long[:50]:
            w = m.group(0)
            typed = type_in_wrong_layout(w, wl)
            inp = s[: m.start()] + typed + s[m.end():]
            rows.append((kind, wl, "synthetic", f"ai-forever/spellcheck_benchmark {src} word={m.start()} len={len(m.group(1))}", inp, s))
    rows = [r for r in rows if "\t" not in r[4]]
    out = OUT / "bench_v2.tsv"
    with out.open("w", encoding="utf-8") as f:
        f.write("id\tcategory\tlang\torigin\tsource\tinput\texpected\n")
        for i, r in enumerate(rows, 1):
            f.write(f"v{i:05d}\t" + "\t".join(r) + "\n")
    h = hashlib.sha256(out.read_bytes()).hexdigest()
    (OUT / "bench_v2.sha256").write_text(f"{h}  bench_v2.tsv\n")
    print(len(rows), h)


main()
