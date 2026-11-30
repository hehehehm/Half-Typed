#!/usr/bin/env python3

import re, sys, random, math
import numpy as np
from train import symbols, encode, BOUND, EN_KEYS, RU_KEYS

EN2RU = dict(zip(EN_KEYS, RU_KEYS))
RU2EN = {v: k for k, v in EN2RU.items()}


def load(path):
    raw = open(path, "rb").read()
    order, A = raw[4], raw[5]
    q = np.frombuffer(raw[6:], dtype=np.uint8).reshape((A,) * order)
    return order, A, q


def logp(model, word, lang):
    order, A, q = model
    b = symbols(lang).index(BOUND)
    seq = [b] * (order - 1) + encode(word, lang) + [b]
    s = 0
    for i in range(order - 1, len(seq)):
        s += int(q[tuple(seq[i - order + 1 : i + 1])])
    return -s / 8.0


def to_other(word, src):
    if src == "ru":
        return "".join(RU2EN.get(c, c) for c in word.lower())
    return "".join(EN2RU.get(c, c) for c in word.lower())


LEAD_SIGN_BITS, TRAIL_SIGN_BITS = 6.6, 3.3


def reading(w, o, lang, olang):
    a = set(symbols(lang)[:-2])
    b = set(symbols(olang)[:-2])
    i, j = 0, len(w)
    while i < j and w[i] not in a:
        i += 1
    while j > i and w[j - 1] not in a:
        j -= 1
    lead = sum(1 for k in range(0, i) if o[k] in b)
    trail = sum(1 for k in range(j, len(w)) if o[k] in b)
    return w[i:j], lead * LEAD_SIGN_BITS + trail * TRAIL_SIGN_BITS


def llr(models, word, src):
    alpha = set(symbols(src)[:-2])
    w = word.lower().replace("ё", "е")
    best = llr_one(models, w, src)
    n = len(w)
    while n > 1 and w[n - 1] not in alpha:
        n -= 1
        best = max(best, llr_one(models, w[:n], src))
    return best


def llr_one(models, word, src):
    dst = "en" if src == "ru" else "ru"
    w = word.lower().replace("ё", "е")
    o = to_other(word, src).replace("ё", "е")
    a, pa = reading(w, o, src, dst)
    b, pb = reading(o, w, dst, src)
    if not a or not b:
        return 0.0
    return (logp(models[dst], b, dst) - pb) - (logp(models[src], a, src) - pa)


WORD = {"ru": re.compile(r"[а-яё]+", re.I), "en": re.compile(r"[a-z]+(?:'[a-z]+)?", re.I)}


def dev_tokens(path, lang, n, rng):
    toks = []
    for line in open(path, encoding="utf-8"):
        toks.extend(m.group(0) for m in WORD[lang].finditer(line))
    rng.shuffle(toks)
    return toks[:n]


def auc(neg, pos):
    allv = sorted([(v, 0) for v in neg] + [(v, 1) for v in pos])
    r = 0; npos = 0; s = 0
    for i, (v, y) in enumerate(allv):
        if y:
            s += i
    n1, n0 = len(pos), len(neg)
    return (s - n1 * (n1 - 1) / 2) / (n1 * n0)


if __name__ == "__main__":
    tag = sys.argv[1]
    models = {"ru": load(f"ru{tag}.bin"), "en": load(f"en{tag}.bin")}
    rng = random.Random(1)
    for src in ("ru", "en"):
        dst = "en" if src == "ru" else "ru"
        neg = dev_tokens(f"{src}.dev.txt", src, 20000, rng)
        pos_words = dev_tokens(f"{dst}.dev.txt", dst, 20000, rng)
        pos = [to_other(w, dst) for w in pos_words]
        pos = [w for w in pos if all(c.isalpha() for c in w) or True]
        for lo, hi in ((1, 1), (2, 2), (3, 3), (4, 4), (5, 6), (7, 99)):
            nv = [llr(models, w, src) for w in neg if lo <= len(w) <= hi]
            pv = [llr(models, w, src) for w in pos if lo <= len(w) <= hi]
            if nv and pv:
                fp = sum(v > 0 for v in nv) / len(nv)
                fn = sum(v <= 0 for v in pv) / len(pv)
                print(f"{tag} src={src} len {lo}-{hi}: n={len(nv)}/{len(pv)} auc={auc(nv, pv):.4f} fp@0={fp:.4f} fn@0={fn:.4f}")
