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
