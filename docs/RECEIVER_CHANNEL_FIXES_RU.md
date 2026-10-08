# Receiver methods и отказавшие отправки Channel

Дата: 2026-10-08. KR-046 закрыт; COST-06 native try_send slice реализован.

## Receiver

Method prototypes генерируются до пользовательских functions и handlers.
Declarations и definitions используют общий signature emitter, включая скрытый
Text owner parameter, List take flag, fallible status/out и external resource
parameter representation. View/edit receiver передаётся напрямую; owning receiver
передаёт свой address. Method calls через my работают с тем же правилом.

Shared AST receiver-effect summary используется frontend и codegen.
Field/whole writes, mutable forwarding и вызовы изменяющих my.methods делают
receiver mutable. Условные записи считаются возможными; mutation проходит по
recursive cycles. Pure recursive methods остаются читающими.
Legacy raw for clauses conservatively mutable: текстовый C не анализируется.

Читающий метод принимает const receiver. View/constant могут вызывать только
такие методы; SC-SEM-040 отклоняет mutating ordinary и danger calls.
On error не даёт права изменять view. Нет cast-away const, hidden struct-copy,
нового source modifier или изменений синтаксиса. Это bounded receiver summary,
не полный межпроцедурный alias/effect checker для произвольных ресурсов.

borrowed_method_contracts проверяет original/formatted source, O0/O2,
C warnings-as-errors для declaration ordering, pointer type и discarded const,
read/write forwarding, later self methods, recursive cycles, owning Text getter,
List/Text hidden parameters, fallible calls и semantic negative guards.

## Native Channel preflight

Text/struct try_send проверяет closed/full под nonblocking try-lock до snapshot.
При lock contention сразу возвращает false. Copy не выполняется под queue lock.
Preflight не резервирует slot: raw enqueue повторяет locked check, а failed
enqueue освобождает prepared snapshot. Поэтому close/full transition между
двумя проверками не теряет payload и не отправляет данные в закрытый Channel.

Все call-site arguments по-прежнему вычисляются до вызова: allocation внутри
concat или пользовательской функции-аргумента этой оптимизацией не отменяется.
Zero-work budget относится к дополнительному Channel snapshot, не к подготовке
выражения аргумента. Scalar try_send, blocking send и send_for не менялись.

ESP-IDF preflight пока проверяет только closed; full rejection происходит в
существующем xQueueSend. Allocating payload по-прежнему не разрешён в ISR/static
profile. Native zero-copy rejection не обещается для full RTOS queue.
Новые FreeRTOS queue APIs и hardware smoke этим checkpoint не добавляются.

## Метрики и tradeoffs

Counters проверены O0/O2 при n=32/128/512 для Text и text-bearing struct.
Baseline Text length=512, rejected sends=512:

| Метрика | До | После |
|---|---:|---:|
| Snapshot allocations | 512 | 0 |
| strlen scanned bytes | 262144 | 0 |
| Explicit payload copied bytes | 262656 | 0 |

Accepted sends сохраняют независимый snapshot: 128 sends дают 128 allocations,
все messages успешно доставлены. Accepted path получает дополнительную попытку
lock; universal CPU speedup не заявляется, contention throughput ещё не измерен.
Counters не потокобезопасны и используются только в однопоточных measurements.
Concurrency correctness отдельно проверяется под TSan без этих hooks.

channel_reject_cost_contracts проверяет также Windows/POSIX contention и
детерминированные close/full transitions между preflight и enqueue с cleanup
observer. Payload OOM atomicity и пять concurrent producers сохраняют прежние
payload_ownership_contracts.

## Приёмка и далее

Windows: 201 distinct selected tests passed; ASan/UBSan-enabled suites:
52 distinct passed с leak detection; TSan: 2 selected passed. Числа включают
semantic/shape guards, не означают полный compiler suite.
Clippy -D warnings, owned rustfmt, diff check и sanitizer script syntax check
входят в checkpoint. Installed CLI, HTML build, GUI и hardware acceptance
не обновлялись. ESP-IDF проверен только существующими codegen guards.

Далее: COST-05 narrow nested subtree replacement/Task adoption,
затем COST-03 internal/container Text metadata; ESP full-queue fast reject
остаётся отдельным платформенным пунктом.
