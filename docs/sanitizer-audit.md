# Санитайзерный аудит runtime

Дата: 2026-10-02. База: `7ffcde7`, версия `1.2.0-rc.4`.
Это внутренний отчёт, а не утверждение о готовности релиза.
Реализация компилятора и runtime не менялась.

## Окружение и достоверность

Прогон выполнен в Ubuntu 22.04 под WSL2, x86_64. GCC 12.3 и пакеты
`libasan8`, `libubsan1`, `libtsan2` уже были установлены. После перезагрузки
WSL запускается: прежний блокер виртуализации больше не воспроизводится.
Legacy-тест `codegen_e2e` самостоятельно выбирает установленный GCC 11.4,
а наборы общего helper используют явно заданный `CC=gcc-12`.

Текущий Windows/GCC не заменялся. Загрузка отдельного Windows LLVM-MinGW
была отменена: Linux-среда уже обеспечивает все три нужных инструмента,
а загрузка дополнительного toolchain шла слишком медленно. Частичные
архивы удалены. Native Windows sanitizer run не заявляется.

ASan проверяет доступ к памяти; LeakSanitizer дополнительно включён через
`detect_leaks=1`; UBSan останавливается на первой найденной ошибке, без
recover. TSan запускается отдельно от ASan. Только запускаемый TSan-процесс
получает `setarch x86_64 -R`, как в существующей CI gate. Глобальные настройки
ASLR и виртуализации не менялись.

Тест `sanitizer_audit` проверяет не только сборку: заведомый use-after-free,
signed overflow и отдельная data race должны завершиться с ошибкой и
соответствующим отчётом. Все три положительных контроля обнаружения прошли.
Эти ошибки принадлежат контрольным C-программам, а не Skadi.

## Результаты

| Набор | ASan/UBSan с проверкой утечек |
|---|---|
| `runtime_sanitizer_contracts` | Пройден обмен индексных Text List значений после ввода и выхода из scope |
| `codegen_e2e`: sanitized runtime stress | Пройден List/Text/Path/fs сценарий |
| `arithmetic_audit` | 2 теста прошли; 1728 boundary cases, каждый в ordinary и formatted `-O2` |
| `audit_contracts` | 6 прошли, 2 упали: function-local List и isolated builtins leaks |
| `builtin_contracts` | 4 прошли, 1 упал: утечки в общем builtin executable |
| `composition_contracts` | 6 прошли, 1 упал: временный Text из slice |
| `configured_numeric_audit` | 1 прошёл; known KR-030 не запускался в активном наборе |
| `fault_contracts` | 2 прошли |
| `method_contracts` | 6 прошли |
| `numeric_contracts` | 3 прошли |
| `scalar_composition_audit` | 3 активных прошли; 4 известных KR запускаются отдельно |
| `startup_fault_audit` | 1 тест с пятью construction failures прошёл |
| `workflow_audit` | 6 прошли |

Расширенный активный набор: **40 passed, 4 failed, 5 ignored**.
Это четыре Rust-теста, а не четыре новых независимых дефекта.
Known KR не объявляются исправленными из-за того, что обязательный небольшой
sanitizer contract зелёный.

TSan: обязательный Task/Channel сценарий на 10 000 сообщений прошёл.
Все шесть `workflow_audit` тестов прошли, включая 3 producers/3 consumers,
capacity 1/3/16 и close/stop. Расширенный `e2e_concurrency_stress_schedules`
также прошёл: 5 producers/consumers, waiters, stop/wait и повторное
использование канала. Это не доказательство отсутствия всех возможных races.

## Подтверждённые дефекты

Четыре провала активного ASan/UBSan набора соответствуют уже открытым
KR-018/019: временные Text allocations и function-local List storage.
В частности, `fs.list` внутри функции оставляет backing storage; `read`
и `write` в isolated сценариях оставляют временный Text; return элемента
локального Text List не освобождает List и его snapshot.

Отдельно исполнены известные reproducer-наборы:
`known_regressions` на Linux дал 38 failed / 2 passed; четыре scalar KR
упали. KR-013/014 на GCC 12 выполняются, тогда как Windows/GCC 15 отвергает
соответствующий C: это разница строгости toolchain, не исправление lowering.
Один Windows-only root test не включается на Linux; CLI Unicode filename
и configured Int minimum reproducer здесь не запускались.

ASan уточнил последствия известных сценариев:

- KR-007/011/024/031: чтение освобождённого Text, в том числе после Task/Channel.
- KR-008: кроме потерянной прежней аллокации, cleanup литерала читает память
  перед его началом в `sk_header_from_ptr`: global-buffer-overflow.
  Дополнительный reproducer проверяет исходный C без cleanup observer,
  затем инструментированный C, в ordinary/`-O2`: проблема не привнесена
  тестовым счётчиком аллокаций.
- KR-010: ошибочная глубина указателя List может не остановиться при сборке
  старым GCC, а привести к stack-buffer-overflow при push.
- KR-023: повторная очистка скопированного List обращается к уже освобождённому
  allocation header.
- KR-038: UBSan подтверждает непредставимое отрицание `i64 MIN` в abs lowering.

Новые ID не добавлены; первоначальный реестр содержал 38 классов дефектов.

## Повторная проверка первого пакета исправлений

2026-10-02: девять дефектов сложности 1 и KR-010 исправлены;
открытыми остаются 28 классов. Исторические результаты выше не переписываются.
В Ubuntu/WSL, GCC 12, ASan/UBSan с `detect_leaks=1`, без recovery, прошли:

- `known_regressions`: 8 активных исторических reproducers, включая edit List;
- `release_fix_contracts`: 7 дополнительных regression contracts;
- `scalar_composition_audit`: 5 активных тестов, включая checked abs;
- `fault_contracts`: 2 теста, включая обработку fclose failure.

Проверки включают ordinary/`-O2`, форматирование исходника, borrowed pop target,
Text/Path List и forwarding edit borrow. Исправление KR-010 устраняет лишний
уровень указателя, а не скрывает предупреждение cast-ом. Эти наборы добавлены
в постоянный ASan runner. Это целевой повторный прогон, не заявление о закрытии
остальных memory defects или о полном зелёном sanitizer audit.

Дополнительный `composition_contracts` дал 6 passed / 1 failed: прежняя
утечка временного slice (KR-018, 49 bytes) остаётся. Семейства List, теперь
включая Text/Path pop, прошли этот sanitizer-прогон.

## Повторная проверка runtime-зависимостей

2026-10-02: закрыты KR-001/002/020; реестр содержит 24 открытых класса.
В WSL/GCC 12 все три `runtime_dependency_contracts` прошли ASan/UBSan
с `detect_leaks=1` и остановкой на первой ошибке. Проверены вложенные fs/text
вызовы, функции, методы, recovery-блок, исходный/formatted текст и ordinary/`-O2`.
Доступ к аргументам процесса из функций, методов и worker также прошёл TSan.

В этих сценариях временные значения размещены в явном `Memory`, в worker
используется собственный регион. Это штатная модель размещения, не отключение
LeakSanitizer. Heap-утечки KR-018/019 не исправлены; полный расширенный
sanitizer audit по-прежнему не объявляется зелёным. Новые сценарии включены
в постоянный sanitizer runner.

## Немеморийный checkpoint

2026-10-02: исправлены KR-005/009/012/015/016/025/026/028/030/035/036.
В WSL/GCC 12 целевой ASan/UBSan-прогон с `detect_leaks=1` дал 17 passed:
`scalar_fix_contracts` (8), `scalar_composition_audit` (7),
`configured_numeric_audit` (2). Отдельный TSan-прогон всех восьми
`scalar_fix_contracts` прошёл. Windows CLI reproducer KR-028 тоже прошёл.
Полный workspace-прогон на момент checkpoint ещё выполнялся; его итог
не объявляется подтверждённым. Ownership/cleanup дефекты остаются открытыми.
Ошибки не исправлялись, ожидания тестов не ослаблялись, sanitizer checks
и leak detection не отключались.

## Cleanup при выходе из цикла

2026-10-05: KR-029 исправлен; остаются 12 открытых классов из 38 найденных.
WSL/GCC 12: `loop_cleanup_contracts` (10), `fault_contracts` (3) и
`workflow_audit` (6) дали **19 passed / 0 failed** под ASan/UBSan,
с `detect_leaks=1`, `halt_on_error=1` и обычной/`-O2` сборкой C.
Отдельный TSan-прогон worker-loop дал **1 passed / 0 failed**.
Оба detector-control прогона прошли: ASan/UBSan обнаруживают намеренные
use-after-free/overflow, TSan обнаруживает намеренную гонку. Два исходных
KR-029 reproducer-сценария отдельно прошли ASan/UBSan внутри активного теста.
Три workers проверяют thread-local regions и cleanup heap Text после continue/break;
legacy global allocation counter в этом сценарии не вставляется, чтобы сам
наблюдатель не создавал гонку. Проверяется неизменённый сгенерированный C.

На Windows те же десять loop-проверок и три fault-проверки прошли без sanitizer
flags. File observer учитывает `_wfopen` и имеет положительный контроль с
намеренной утечкой файла. Исправление не отключает санитайзеры и не меняет
ожидания оставшихся KR-007/008/011/018/019/023/024/031/033.
Полный расширенный sanitizer audit всё ещё не объявляется зелёным.

## Indexed Text/Path OOM

2026-10-05: KR-033 закрыт; реестр содержит 27 исправленных и 11 открытых
классов из 38 найденных. WSL/GCC 12: ASan/UBSan с `detect_leaks=1` дал
первоначально **22 passed / 0 failed**: `indexed_text_failure_contracts` (9),
`loop_cleanup_contracts` (10), `fault_contracts` (3). Два исходных KR-033
reproducer-теста отдельно прошли ASan/UBSan. Targeted TSan Task join boundary
дал **1 passed / 0 failed**. Проверены ordinary/`-O2`, исходный/formatted код.

Индексы/RHS вычисляются один раз; snapshot failure сохраняет старое значение,
danger handler допускает retry, а clear позволяет повторно использовать регион.
OOM unwind освобождает local owners и move-параметры. При unjoined Task
проверяется безопасный fatal SC-RT-303 вместо освобождения живого окружения;
после wait проверяется нормальный placement recovery. Это отрицательный
runtime contract, не отключение leak detection или TSan.

После добавления защиты от OOM при вычислении индекса/RHS и проверки
return-call forwarding все десять `indexed_text_failure_contracts` отдельно
прошли ASan/UBSan с теми же обязательными flags. Injection проверяет отказ
как chunk descriptor, так и chunk buffer; дополнительные Windows-прогоны
codegen shape и workflow также прошли.

После финальной правки readonly setter-параметра повторный ASan/UBSan-прогон
дал **10 passed / 0 failed**, targeted TSan Task boundary — **1 passed / 0 failed**.
Windows workspace дал **691 passed / 0 failed / 15 ignored**; отдельная проверка
финальной setter-сигнатуры дала ещё 20 passed. `fmt` и strict Clippy прошли.

Полный расширенный sanitizer audit не объявляется зелёным: остальные
Text/List lifetime-дефекты остаются открытыми. Linux-only namespace collision
для пользовательской функции `index` дополнительно воспроизведён как KR-022
и сохранён ignored; он не относится к allocator OOM и здесь не исправлялся.

## Checkpoint KR-006/017/022

2026-10-05: все десять `scalar_namespace_contracts` прошли ASan/UBSan с
`detect_leaks=1:halt_on_error=1` и обязательным native compiler. В них входят
four-width Canvas checksum, full-width literals, bounds, C namespace и ABI
проверки. Два targeted TSan сценария (checksum через Task и функции/native
names с Channel/Task) также прошли: 2 passed / 0 failed. Linux-only `index`
reproducer и C keyword reproducer прошли ordinary в WSL: 2 passed / 0 failed.

Реестр теперь содержит 30 закрытых и 8 открытых ID. Оставшиеся memory-дефекты
не закрыты; общий расширенный ASan audit по-прежнему нельзя объявить зелёным.

Финальные десять namespace/numeric контрактов повторно прошли ASan/UBSan
после проверки qualified type names и source debug frames. Обычные WSL
C ABI/Canvas/codegen/Task frontend/embedded наборы дали 112 passed / 0 failed.
Финальный Windows workspace: 705 passed / 0 failed / 11 ignored; format check
и strict Clippy также прошли.

## Повторение

### Checkpoint 2026-10-06

Первый checkpoint: `list_lifetime_contracts` (20), `loop_cleanup_contracts` (10) и
`indexed_text_failure_contracts` (10) прошли в WSL/GCC 12 под ASan/UBSan:
**40 passed / 0 failed**, с leak detection, halt-on-error и обязательным native
compiler. Два отдельных TSan сценария проверили worker-local Lists и два
Task(Text) results: **2 passed / 0 failed**.

KR-019 закрыт; прямой возврат Text и Task(Text) исправлены, но KR-007 целиком
остаётся открытым из-за struct payload.

После этого выявлен и исправлен KR-039: implicit cleanup читал freed growth
payload после Memory.clear. Перед исправлением targeted ASan reproducer упал с
heap-use-after-free в sk_header_from_ptr; trace сохранён в
`target/list-region-clear-before.log`. Text heap provenance теперь фиксируется
до clear, а region List cleanup не обходит уничтоженные snapshots.
Финальный набор из 21 lifetime-теста и двух соседних наборов прошёл ASan/UBSan:
**41 passed / 0 failed**. Реестр: 32 закрытых / 7 открытых ID.
Остальные известные lifetime-дефекты не скрыты и не объявляются sanitizer-clean.

Первый расширенный compiler-прогон выявил устаревшие shape assertions после
перехода к cleanup slots и snapshot lowering, а также stale KR-019 lookup в
historical runner. Assertions обновлены, reproducer сохранён в активном наборе.
Первый общий Windows workspace-прогон остановлен как проверяющий старый снимок
во время параллельной доводки tooling. Его результат не считается финальной
приёмкой текущего workspace.

Финальный полный `cargo test -p skadi-compiler --quiet --no-fail-fast` в WSL
дал **608 passed / 0 failed / 8 ignored**. Windows targeted набор дал
**199 passed / 0 failed / 8 ignored**. Compiler Clippy с `-D warnings`,
форматирование изменённых Rust-файлов и diff check прошли. Это compiler
checkpoint, не приёмка параллельно меняющегося CLI/TUI workspace или HTML site.

### List copy contract, 2026-10-06

Принятый independent-copy контракт реализован в declaration/assignment и
value parameters функций/методов. Fresh factory/literal rvalues имеют одного
владельца и могут передаваться без лишней копии. Existing List replacement
сохраняет allocator и старый payload при отказе.

18 list_copy_contracts и три соседних lifetime/loop/indexed-failure набора
прошли ASan/UBSan: **59 passed / 0 failed**, leak detection не отключалась.
Five-worker copy-by-value scenario прошёл TSan: **1 passed / 0 failed**.
Полный compiler в WSL: **628 passed / 0 failed / 7 ignored**; Windows targeted:
**183 passed / 0 failed / 7 ignored**. Compiler Clippy и format/diff checks прошли.
KR-023 закрыт; List insertion variant KR-011 исправлен, field assignment ещё
открыт. Новый KR-040 сохраняет frontend reproducer потери Memory provenance
на factory return. Общий расширенный sanitizer audit не объявляется зелёным.

### Factory provenance checkpoint

2026-10-06: factory_provenance_contracts (16), list_copy_contracts (18) и
list_lifetime_contracts (21) прошли ASan/UBSan: **55 passed / 0 failed**, с leak
detection и обязательным native compiler. Недопустимые use-after-clear paths
отклоняются frontend; они не запускаются как будто это допустимые программы.
Допустимые heap snapshots и region reuse проходят original/formatted и -O2.
Полный compiler в WSL: **645 passed / 0 failed / 6 ignored**; Windows targeted:
**148 passed / 0 failed / 6 ignored**. KR-040 закрыт; известные KR-008/031 и
прочие runtime ownership дефекты остаются открытыми.

### Запуск

В Linux или терминале WSL, из корня репозитория:

```sh
CC=gcc-12 bash scripts/run_sanitizer_audit.sh both
CC=gcc-12 bash scripts/run_sanitizer_audit.sh asan
CC=gcc-12 bash scripts/run_sanitizer_audit.sh tsan
```

Если используется другой совместимый compiler, задать его через `CC`.
Скрипт не устанавливает пакеты и не меняет системный PATH. При необходимости
в Ubuntu установить `gcc-12 libasan8 libubsan1 libtsan2` обычным apt workflow.
Rust/Cargo нужны внутри Linux-среды. Cargo build directory по умолчанию
размещается в Linux user cache, а не используется совместно с Windows target.

Логи сохраняются в `target/sanitizer-audit/`, вне Git. Скрипт возвращает 1,
если какой-либо набор упал. На checkpoint 2026-10-07 полный `asan` зелёный;
ожидание ошибки из-за KR-018/019 относится к прежним прогонам. `tsan` также
зелёный на проверенных сценариях.
Провал control probe прекращает соответствующий режим: отсутствие runtime
или права на setarch не объявляются ошибкой языка.

Для отдельного теста общего helper доступна настройка
`SKADI_AUDIT_SANITIZERS=address,undefined` либо `thread`.
Она не влияет на Rust frontend и не инструментирует стороннюю библиотеку,
собранную отдельно без sanitizer flags. Legacy helpers со своей сборкой
C требуют собственных flags, как существующие sanitizer gates.

Наличие `--ignored` требуется явно для известных дефектов. Обычный
`cargo test` не включает полный sanitizer audit автоматически.

После добавления harness повторный `cargo test --workspace --quiet`, Clippy
с `-D warnings`, format check и strict HTML build прошли. Docs consistency
сохраняет прежний отдельный blocker: отсутствующий route у tutorial draft
`SKADI_TUTORIAL_RU.md`. Этот соседний незавершённый документ не изменялся.

Официальные справки: [AddressSanitizer](https://clang.llvm.org/docs/AddressSanitizer.html),
[UndefinedBehaviorSanitizer](https://clang.llvm.org/docs/UndefinedBehaviorSanitizer.html),
[ThreadSanitizer](https://clang.llvm.org/docs/ThreadSanitizer.html).

## Text/Path ownership checkpoint, 2026-10-06

KR-008/031 переведены в активные regression tests. Mutable binding owner,
snapshot-before-release, allocator-preserving assignment и edit forwarding
заменяют прежний cleanup текущего raw pointer с неизменным флагом владения.
Literal и region-cleared pointers больше не передаются в header inspection
при cleanup. Pop snapshot failure сохраняет List и target.

Новый `text_assignment_contracts` содержит 24 tests, в том числе heap OOM,
bounded region OOM, failed cross-allocator adoption, File.read_all failure,
Task/timed wait, self-RHS, scope exit и factory provenance. ASan/UBSan и
heap counters используются одновременно; leak detection не отключается.
Набор включён в официальный audit script вместе с отдельным TSan task test.

Финальные Text/lifetime/provenance suites под ASan/UBSan: **61 passed / 0 failed**,
`detect_leaks=1:halt_on_error=1`; отдельный TSan Task/timed wait: **1 passed / 0 failed**.
WSL compiler без opt-in sanitizer flags: **671 passed / 0 failed / 4 ignored**;
Windows targeted: **119 passed / 0 failed / 4 ignored**. Logs: `target/` с
префиксом `text-assignment-`; это локальные generated artifacts, не часть Git.

KR-007/011/018/024 остаются открытыми. Это focused checkpoint, не новый
полный sanitizer audit всех комбинаций и не доказательство отсутствия дефектов.

## Закрытие payload ownership, 2026-10-07

KR-007/011/018/024 активны. Struct snapshots/field ownership, Channel snapshots,
unread backlog teardown, pre-start Task captures и statement/condition temporary
cleanup проверяются в `payload_ownership_contracts`. Служебные записи temporary
lifetime размещаются на стеке; leaks не обходятся GC, process-lifetime storage
или отключением detector. Whole-copy и pop сохраняют прежнее значение при OOM.

Полный официальный `run_sanitizer_audit.sh asan` завершился с exit status 0,
включая detector controls, runtime/legacy stress и active contracts. Leak detection
включён. Следовательно, прежнее ожидание красного ASan audit относится только
к историческим checkpoint выше, а не к текущему коду. Зелёный прогон остаётся
ограниченным проверенными сценариями, а не гарантией отсутствия иных дефектов.

Итоговый счётчик полного ASan audit: **243 passed / 0 failed / 0 ignored**.
Финальный `payload_ownership_contracts`: **21 passed / 0 failed** под ASan/UBSan
и **21 passed / 0 failed** под TSan. WSL compiler: **696 passed / 0 failed / 0 ignored**;
Windows targeted: **158 passed / 0 failed / 0 ignored**. Logs полного audit
находятся в `target/sanitizer-audit/`, focused logs имеют префикс `payload-`.
