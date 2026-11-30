#!/usr/bin/env python3

import math, os, sys, struct
import numpy as np

EN_KEYS = "`qwertyuiop[]asdfghjkl;'zxcvbnm,."
RU_KEYS = "ёйцукенгшщзхъфывапролджэячсмитьбю"
ALPHA = {"en": "abcdefghijklmnopqrstuvwxyz'", "ru": "абвгдежзийклмнопрстуфхцчшщъыьэюя"}
BOUND, OTHER = "#", "~"


def symbols(lang):
    return ALPHA[lang] + BOUND + OTHER


def encode(word, lang):
    s = symbols(lang)
    idx = {c: i for i, c in enumerate(s)}
    o = idx[OTHER]
    return [idx.get(c, o) for c in word.lower().replace("ё", "е")]


def load_words(path, lang, extra):
    words = {}
    for line in open(path, encoding="utf-8"):
        w, t, k = line.rstrip("\n").split("\t")
        n = int(t) + int(k)
        if n >= 2 and len(w) <= 24:
            words[w] = n
    for f in extra:
        for line in open(f, encoding="utf-8"):
            w = line.strip().lower().replace("ё", "е")
            if w and not w.startswith("#") and all(c in ALPHA[lang] for c in w):
                words[w] = max(words.get(w, 0), 2)
    return words


ALPHA_POW = float(os.environ.get("LKCM_POW", "0"))


def weight(n):
    return n ** ALPHA_POW if ALPHA_POW > 0 else 1.0 + math.log(n)


def train(words, lang, order):
    A = len(symbols(lang))
    b = symbols(lang).index(BOUND)
    idx, wts = [], []
    for w, n in words.items():
        wt = weight(n)
        seq = [b] * (order - 1) + encode(w, lang) + [b]
        for i in range(order - 1, len(seq)):
            v = 0
            for c in seq[i - order + 1 : i + 1]:
                v = v * A + c
            idx.append(v)
            wts.append(wt)
    top = np.bincount(np.array(idx), weights=np.array(wts), minlength=A ** order).reshape((A,) * order)
    counts = [top.sum(axis=tuple(range(order - 1 - k))) if k < order - 1 else top for k in range(order)]
    p = np.full((A,), 1.0 / A)
    for k in range(order):
        c = counts[k]
        tot = c.sum(axis=-1, keepdims=True)
        types = (c > 0).sum(axis=-1, keepdims=True).astype(np.float64)
        if k == 0:
            pk = (c + types * p) / (tot + types)
        else:
            lower_b = np.broadcast_to(p.reshape((1,) + p.shape), c.shape)
            pk = np.where(tot > 0, (c + types * lower_b) / np.maximum(tot + types, 1e-12), lower_b)
        p = pk
    return p


def quantise(p):
    q = np.round(-np.log2(np.maximum(p, 2.0 ** -31.875)) * 8.0)
    return np.clip(q, 0, 255).astype(np.uint8)


def write(path, lang, order, q):
    s = symbols(lang).encode("utf-8")
    with open(path, "wb") as f:
        f.write(b"LKCM")
        f.write(struct.pack("<BB", order, len(symbols(lang))))
        f.write(q.tobytes(order="C"))


if __name__ == "__main__":
    lang, words_tsv, out, order = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    extra = sys.argv[5:]
    words = load_words(words_tsv, lang, extra)
    p = train(words, lang, order)
    write(out, lang, order, quantise(p))
    print(lang, len(words), "words", p.shape)
