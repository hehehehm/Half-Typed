# Общий тестовый набор Typed 0.5

`bench.tsv` заморожен. Сумма: `bench.sha256` (проверка: `cd crates/core/tests/data/bench && sha256sum -c bench.sha256`). Набор не перегенерировать без решения владельца; новая версия набора получает новое имя файла.

Колонки: `id`, `category`, `lang` (ru, en, mixed), `origin`, `source`, `input` (что пришло с клавиатуры), `expected`.

## origin

- `corpus` — предложения Tatoeba из `tests/data/heldout_{ru,en}.txt` (CC BY 2.0 FR, отложены из обучения n-грамм). Текст написан людьми, но не набран пользователем Typed.
- `curated` — записи из репозитория: `tests/data/typist_real_failures.txt`, `typist_chat.txt`, `typist_spelling.txt`, примеры из `docs/dev/KNOWN_ISSUES.md`, `docs/dev/DECISIONS.md`, `README.md`.
- `list` — слова из `data/en_brands.txt`, `data/ru_brands.txt`, `data/en_tech.txt`.
- `synthetic` — ошибки, внесённые `tools/bench/build_bench.py` (seed 20261130) в предложения Tatoeba. В `source` указаны строка и вид ошибки.

Записанного набора текста живых пользователей в наборе нет.

## Категории

- `keep_plain`, `keep_name`, `keep_rare` — предложения Tatoeba без ошибок: обычные, с именем не в начале, со словом вне ранжированного списка `data/{lang}.txt`.
- `keep_chat`, `keep_slang`, `keep_code_url`, `keep_mixed` — строки `typist_chat.txt`.
- `keep_brand` — бренды и технические слова по одному.
- `keep_regress`, `keep_known` — правильные записи из `typist_real_failures.txt` и известных проблем.
- `layout_phrase` — всё предложение набрано в другой раскладке.
- `layout_tail` — с некоторого слова до конца предложения набрано в другой раскладке.
- `typo` — одна опечатка (соседняя клавиша, перестановка, пропуск, лишняя буква, удвоение) в слове от 5 букв.
- `short` — опечатка или другая раскладка в слове из 2–4 букв, плюс «провести уладит».
- `spelling` — орфографические ошибки по одному слову.
- `fix_regress`, `fix_known` — ошибки из `typist_real_failures.txt` и известных проблем.

## Прогон

`cargo run --release -p layout_keeper_core --example bench -- crates/core/tests/data/bench/bench.tsv <папка> <метка>`

Ввод воспроизводится по физическим клавишам: после замены движком раскладка системы переключается на `target` замены, как в приложении, и следующие клавиши дают буквы новой раскладки. Смена алфавита во вводе означает ручное переключение пользователем. Настройки: `Config::default()`.

Пословный счёт, если число слов во вводе, выводе и ожидаемом совпадает, иначе запись считается одним словом:

- `fixed` — ошибочное слово стало ожидаемым;
- `wrong` — ошибочное слово изменено, но не в ожидаемое;
- `missed` — ошибочное слово не изменено;
- `false` — правильное слово изменено.

Главная метрика: `spoiled_per_100_fixes = 100 × (wrong + false) / fixed`. Вспомогательные: `recall_pct = fixed / need` по категориям, `false_per_1000_clean`.

В `layout_phrase` и `layout_tail` каждое слово после переключения раскладки считается отдельным исправлением, поэтому главную метрику стоит смотреть и без этих категорий.

## bench_v2.tsv

Второй набор, `bench.tsv` не изменён. Сумма: `bench_v2.sha256`. Генератор: `python3 tools/bench/build_bench_v2.py <папка с json>` (seed 20261201); json берутся из [ai-forever/spellcheck_benchmark](https://huggingface.co/datasets/ai-forever/spellcheck_benchmark) (**MIT**): `data/GitHubTypoCorpusRu/test.json`, `data/RUSpellRU/test.json`, `data/MultidomainGold/social_media/test.json`, `data/MultidomainGold/web/test.json`. Используется только исправленный текст (`correction`), строки 10–160 знаков с кириллицей, без слов со смешанными алфавитами.

- `keep_tech` — GitHubTypoCorpusRu: документация и интерфейсы, смешанный RU/EN, код.
- `keep_social` — RUSpellRU: блоги, строчные буквы, сокращения.
- `keep_web` — MultidomainGold, соцсети и веб.
- `keep_abbr` — курированные (MIT) сокращения и короткие слова RU/EN (`рф`, `ПФР`, `кмк`, `kbps`, `TLS`, `ls`) по одному и в короткой фразе.
- `layout_word` — синтетика: в строке из трёх наборов выше одно слово (2–12 букв, есть в словаре, 2/3 — короткие 2–4 буквы) вместе с прилегающим знаком набрано в другой раскладке.

Половина строк каждого корпуса — со словами на латинице. Ложные исправления этот набор ловит в шесть раз чаще, чем `bench.tsv` (6,6 против 1,1 на 1000 слов у 0.3.86).
