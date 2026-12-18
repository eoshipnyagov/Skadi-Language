# Готовность к стабильному релизу

Статус: **draft**, 2026-12-18.
Цель документа: отделить то, что действительно блокирует «более-менее
стабильную» версию, от того, что можно спокойно оставить experimental.
Это не список новых фич.

## 1. Что считать stable

Предлагаемые правила:

- **Stable** — замороженная поверхность: контракт в docs, parser/semantic/
  codegen/runtime, тесты, отсутствие backend-развилки, обещание совместимости
  в рамках major-версии.
- **Experimental** — можно менять без migration-обещания, но поведение
  всё равно должно быть задокументировано и покрыто тестами.
- **Compatibility** — старый синтаксис принимается, formatter ведёт к
  канонической форме; не расширяет стабильную поверхность.
- Стабильный релиз — не «все фичи готовы», а **явно очерченный stable core**
  плюс честно помеченные experimental-слои.

## 2. Предлагаемый stable scope

| Слой | Предложение |
|---|---|
| Core language | типы и литералы, control flow, functions/`danger`/`on error`, structs, places/ownership, `List`, `Text`, `Path`, field access |
| Core tooling | parser, formatter, CLI check/build/run, диагностика |
| Runtime systems | File/fs, Memory, Task/Channel, Time/Duration/ByteSize, Angle/Vec, Canvas/Window |
| Experimental | external ABI, ESP-IDF/embedded, advanced Memory, image/host extensions, package dependencies beyond local paths |

Core language должен быть стабильным первым. Runtime systems можно
стабилизировать по одному, начиная с того, что реально нужно игре:
File/Path/fs, Time/Duration/Angle/Vec, затем Memory, Task/Channel, Canvas.

## 3. P0 — блокеры стабильного релиза

1. **Numeric contract (LG-NUM-004).** Решено: текущая C-подобная модель
   сохраняется — `/` type-directed (Int/fixed-width усекает к нулю, Float
   полное деление), `div` — явное имя целочисленного деления, `mod` — остаток;
   смысл `div` задокументирован в numeric-types. Остаются открытыми N3/N4/N6/N7
   (mixed numeric, zero divisor, exponent, fixed-width literal).
2. **Stable/experimental map и один backend.** Unicode — основной backend;
   у legacy/reference и embedded должны быть явные границы. Нельзя, чтобы
   стабильная фича работала только на одном backend без пометки.
   Compatibility-формы должны иметь одну каноническую форму.
3. **Contract inventory.** Каждый enabled builtin и каждая обещанная форма
   должны иметь behavior contract. Пробел `atan2`/`images.load_rgba8` закрыт
   contract-кейсами (`builtin_contracts` 5/5, см. `e720c9f`); inventory gate
   зелёный.
4. **Verification gate.** Полный `cargo test --workspace` (по отдельной
   команде), e2e/O0-O2, sanitizer-проходы, `cargo clippy --workspace
   --all-targets -- -D warnings`, `cargo fmt --all --check`, docs
   consistency и `mkdocs build --strict`. В stable surface не должно быть
   ignored/красных тестов.
5. **Packaging и ресурсы.** Решить LG-ERG-016: копирует ли `skadi build`
   `assets/` рядом с EXE или это контракт проекта. Определить
   поддерживаемые платформы, C-компиляторы и воспроизводимость сборки.
6. **Release contract.** Версионирование, deprecation policy, migration
   guide, release notes, явный список experimental. Сейчас это не
   зафиксировано как процесс.

## 4. P1 — до стабильного тега, но можно после core

- **Modules/packages:** правила import, visibility, path confinement,
  local dependencies; что считается стабильным package.
- **Ownership/memory:** List value-copy, struct copies, `view`/`move`,
  Memory regions и clear invalidation — закрепить как stable contract или
  оставить experimental.
- **Error model:** решить A10 (index assignment с `on error`) и Q2
  (`.code` у `ErrorInfo`); проверить единообразие `on error` на всех
  checked операциях.
- **Formatter/diagnostics:** канонические формы, лимит строк, подсказки
  `SC-*`; убрать устаревшие compatibility-алиасы из публичных примеров.
- **Tooling:** установка, quick-run, release-артефакты; LSP/отладчик — не
  блокер language stability.

## 5. P2 — после стабильного релиза

- Canvas/embedded/advanced Memory и прочие systems;
- performance-цели и бенчмарки;
- LSP, debugger, richer tooling;
- новые языковые возможности (generics, macros, labels и т.п.) — только
  через RFC и не в stable core.

## 6. Release gates

Минимальный gate для RC:

- нет открытых дефектов в stable surface;
- все контрактные тесты и docs consistency зелёные;
- известные experimental-фичи помечены и не обещают совместимость;
- игра/примеры собираются и headless-сценарии проходят;
- релизные артефакты проверены на заявленных платформах.

## 7. Что не должно задерживать релиз

- желание сделать все systems stable одновременно;
- ESP-IDF, Canvas-расширения, external ABI и advanced Memory;
- новые syntax sugar и второй способ записать ту же операцию;
- косметические улучшения docs, если контракт уже стабилен.

## 8. Главные риски

- **Двойная семантика backend'ов** — незаметная потеря переносимости.
- **Experimental, случайно ставший stable** — без явного списка.
- **Неполный contract inventory** — документация и runtime расходятся.
- **Тихая смена числовой семантики** (`/`, `div`, `mod`) после того, как
  на неё начали опираться проекты.
- **Packaging/ресурсы** — бинарник работает из проекта, но не из Проводника.
