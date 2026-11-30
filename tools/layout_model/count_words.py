#!/usr/bin/env python3

import bz2, html, re, sys, collections

lang, out, tatoeba, wiki, max_wiki = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])
if lang == 'en':
    word_re = re.compile(r"[a-z]+(?:'[a-z]+)?", re.IGNORECASE)
else:
    word_re = re.compile(r"[а-яё]+", re.IGNORECASE)

WIKI_DROP = [re.compile(r) for r in [r"\{\{[^{}]*\}\}", r"<ref[^>]*/>", r"<ref.*?</ref>", r"<[^>]+>", r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\[https?://[^\] ]*( [^\]]*)?\]", r"'''?", r"&[a-z]+;"]]

def tatoeba_lines():
    for line in bz2.open(tatoeba, 'rt', encoding='utf-8'):
        p = line.rstrip('\n').split('\t')
        if len(p) < 3:
            continue
        if int(p[0]) % 50 in (0, 25):
            continue
        yield p[2]

def dev_lines():
    for line in bz2.open(tatoeba, 'rt', encoding='utf-8'):
        p = line.rstrip('\n').split('\t')
        if len(p) >= 3 and int(p[0]) % 50 == 25:
            yield p[2]

def wiki_lines():
    total = 0
    in_text = False
    for line in bz2.open(wiki, 'rt', encoding='utf-8', errors='ignore'):
        if '<text' in line:
            in_text = True
        if in_text:
            s = html.unescape(line)
            if not (s.startswith(('{{', '|', '}}', '{|', '!', '*', '#', '=', '[[')) or len(s) < 40):
                for _ in range(2):
                    s = WIKI_DROP[0].sub(' ', s)
                s = WIKI_DROP[1].sub(' ', s); s = WIKI_DROP[2].sub(' ', s); s = WIKI_DROP[3].sub(' ', s)
                s = WIKI_DROP[4].sub(r'\1', s); s = WIKI_DROP[5].sub(r' \1', s)
                s = WIKI_DROP[6].sub('', s); s = WIKI_DROP[7].sub(' ', s)
                total += s.count(' ') + 1
                yield s
                if total > max_wiki:
                    return
        if '</text>' in line:
            in_text = False

tat = collections.Counter()
for s in tatoeba_lines():
    for m in word_re.finditer(s):
        tat[m.group(0).lower().replace('ё', 'е')] += 1
wik = collections.Counter()
for s in wiki_lines():
    for m in word_re.finditer(s):
        wik[m.group(0).lower().replace('ё', 'е')] += 1
with open(out + '.words.tsv', 'w', encoding='utf-8') as f:
    for w in sorted(set(tat) | set(wik)):
        f.write(f"{w}\t{tat[w]}\t{wik[w]}\n")
with open(out + '.dev.txt', 'w', encoding='utf-8') as f:
    for s in dev_lines():
        f.write(s + '\n')
