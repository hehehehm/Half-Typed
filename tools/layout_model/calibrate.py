#!/usr/bin/env python3

import random, struct, sys
import numpy as np
from evaluate import load, llr, to_other, dev_tokens

BUCKETS = (1, 2, 3, 4, 5, 6, 7)


def bucket(n):
    return max(1, min(n, 7))


def fit(x, y):
    a, b = 0.5, 0.0
    for _ in range(3000):
        z = np.clip(a * x + b, -40, 40)
        p = 1 / (1 + np.exp(-z))
        ga = np.mean((p - y) * x)
        gb = np.mean(p - y)
        a -= 0.05 * ga
        b -= 0.5 * gb
    return a, b


def rare_types(lang, n, rng):
    out = []
    for line in open(f"{lang}.words.tsv", encoding="utf-8"):
        w, t, k = line.rstrip("\n").split("\t")
        if 2 <= int(t) + int(k) <= 50 and len(w) <= 24:
            out.append(w)
    out.sort()
    rng.shuffle(out)
    return out[:n]


def hard(lang, files):
    out = []
    for f in files:
        for l in open(f, encoding="utf-8"):
            w = l.strip()
            if w and not w.startswith("#") and w.isalpha():
                out.append(w)
    return out


if __name__ == "__main__":
    models = {"ru": load("ru4.bin"), "en": load("en4.bin")}
    rng = random.Random(7)
    coef = {}
    for src in ("ru", "en"):
        dst = "en" if src == "ru" else "ru"
        neg = dev_tokens(f"{src}.dev.txt", src, 60000, rng)
        pos = [to_other(w, dst) for w in dev_tokens(f"{dst}.dev.txt", dst, 60000, rng)]
        rneg = rare_types(src, 200000, rng)
        rpos = [to_other(w, dst) for w in rare_types(dst, 200000, rng)]
        for b in BUCKETS:
            nv = np.array([llr(models, w, src) for w in neg if bucket(len(w)) == b])
            pv = np.array([llr(models, w, src) for w in pos if bucket(len(w)) == b])
            rnv = np.array([llr(models, w, src) for w in rneg if bucket(len(w)) == b])
            rpv = np.array([llr(models, w, src) for w in rpos if bucket(len(w)) == b])
            m = min(len(nv), len(pv), len(rnv), len(rpv))
            if m == 0:
                continue
            x = np.concatenate([nv[:m], pv[:m], rnv[:m], rpv[:m]])
            y = np.concatenate([np.zeros(m), np.ones(m), np.zeros(m), np.ones(m)])
            a, c = fit(x, y)
            coef[(src, b)] = (a, c)
            z = a * x + c
            p = 1 / (1 + np.exp(-z))
            bins = np.linspace(0, 1, 11)
            ece = 0
            for i in range(10):
                sel = (p >= bins[i]) & (p < bins[i + 1] if i < 9 else p <= 1)
                if sel.any():
                    ece += sel.mean() * abs(p[sel].mean() - y[sel].mean())
            print(f"src={src} len={b} n={m} a={a:.4f} b={c:.4f} ece={ece:.4f}")
    for src in ("ru", "en"):
        for b in BUCKETS:
            if (src, b) not in coef:
                coef[(src, b)] = coef[(src, b + 1)]
    out_dir = sys.argv[1]
    for lang in ("ru", "en"):
        raw = open(f"{lang}4.bin", "rb").read()
        with open(f"{out_dir}/{lang}_chars.bin", "wb") as f:
            f.write(raw[:6])
            for b in BUCKETS:
                f.write(struct.pack("<ff", *coef[(lang, b)]))
            f.write(raw[6:])
    print("COEF", {f"{k[0]}{k[1]}": (round(v[0], 4), round(v[1], 4)) for k, v in coef.items()})
    D = "/workspace/half-typed/crates/core/data/"
    for src, files in (("en", [D + "en_tech.txt", D + "en_brands.txt"]), ("ru", [D + "ru_brands.txt", D + "ru_clipped.txt", D + "ru_tech_stems.txt"])):
        ws = hard(src, files)
        rng.shuffle(ws)
        ws = ws[:5000]
        ps = []
        for w in ws:
            a, c = coef[(src, bucket(len(w)))]
            ps.append((1 / (1 + np.exp(-(a * llr(models, w, src) + c))), w))
        ps.sort(reverse=True)
        arr = np.array([p for p, _ in ps])
        print(f"hard src={src} n={len(ws)} p>0.5 {np.mean(arr > 0.5):.4f} p>0.9 {np.mean(arr > 0.9):.4f} p>0.99 {np.mean(arr > 0.99):.4f}", [w for _, w in ps[:15]])
