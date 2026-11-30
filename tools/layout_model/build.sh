#!/bin/sh
set -e
src="$1"
work="$2"
here="$(cd "$(dirname "$0")" && pwd)"
data="$here/../../crates/core/data"
mkdir -p "$work"
cd "$work"
python3 "$here/count_words.py" ru ru "$src/rus_sentences.tsv.bz2" "$src/ruwiki-latest-pages-articles1.xml-p1p224167.bz2" 15000000
python3 "$here/count_words.py" en en "$src/eng_sentences.tsv.bz2" "$src/enwiki-latest-pages-articles1.xml-p1p41242.bz2" 15000000
LKCM_POW=0.3 python3 "$here/train.py" ru ru.words.tsv ru4.bin 4 "$data/ru.txt" "$data/ru_extra.txt"
LKCM_POW=0.3 python3 "$here/train.py" en en.words.tsv en4.bin 4 "$data/en.txt" "$data/en_extra.txt"
python3 "$here/calibrate.py" "$data"
