# Codegen: векторы и POD List

Checkpoint: 2026-10-12. Продолжение восстановления прежней языковой поверхности
в Unicode lowering, без legacy fallback или смешивания Text ABI.

## Векторы

Vec2/3/4 используют прежние f32 fields, точные field sets и одинаковую dimension
для vector-vector операций. Поддержаны +/-/negation, integer/float scalar
multiply/divide, dot, length/length_sq, normalize, distance/distance_sq и Vec3
cross. Functions, value/view/edit parameters, fields/methods и Task ABI также
подключены. Векторы не имеют скрытых heap allocations; output требует компонентов.

`unicode_lowering/vectors.rs` вызывает общий `runtime_vectors.rs`, а не содержит
копии native algorithms. Восстановление закрыло KR-049: length использует hypotf,
normalize масштабирует конечные компоненты по max(abs(component)), затем
нормализует scaled vector. Прежний sqrt(dot(v,v)) терял направление на больших/
малых конечных входах. Vec2/3/4 regressions проверяют оба масштаба на O0/O2.
Length_sq/dot не обязаны представлять непомещающиеся квадраты, их IEEE policy
не меняется. Full-vector fingerprint обновлён для намеренной correction;
basic vector arithmetic fingerprint сохранён.

## POD List

Подключены Int, Bool, i8..i64/u8..u64, Float/f32/f64, Angle, Time/Duration/ByteSize,
Vec2/3/4 List. Literal/index/set/push/pop/iterate/len, value/view/edit parameters,
owned returns и обычные record fields/methods используют общий ownership flow.
Пишите явный ElementType List; inference списков этим этапом не расширяется.

`unicode_pod_lists.rs` адаптирует typed slot-array storage к Unicode container
ABI и общему Memory allocator/error boundary. Template следует тому же compact
reserve/copy/take/drop workflow, что и Path List, но не содержит строковых
payload copies. Это не третий compiler backend и не подключение старого Text.
Все POD типы имеют типизированный C data pointer; runtime не вычисляет type
descriptor на каждую операцию. Генерируются только используемые element types,
включая типы unused signatures/fields; helpers не включаются в Text-only программы.

Copy выделяет fresh backing до замены destination; failure сохраняет старое
значение. Cross-region transfer копирует array, same-region take передаёт
ownership без allocation. Heap storage освобождается при scope cleanup;
regional allocations освобождаются clear/scope владельца региона, без rollback
bump allocator. Frontend запрет возврата local region-owned List не ослаблен.
Iteration читает live length/storage, item является value-copy текущего элемента;
producer temporary удерживается до конца обхода. Index/set вычисляют index один
раз и проверяют границы до доступа к актуальному backing.

## Стоимость и проверки

Len/index/set/pop — O(1), без heap allocations. Push — amortized O(1), рост
capacity может копировать backing; явная copy — O(n * sizeof(element)), одна
allocation для непустого heap List. Scalars/vectors копируются непосредственно,
без per-element allocation, UTF-8 validation, reader guards или refcounts.

Native counters на размерах 0/1/64/1024 проверяют отсутствие allocations у
reads/set/pop/push-with-capacity, одну allocation copy и ноль для same-region
take. Source tests проверяют сортировку, independent snapshots, side-effecting
indices/late arguments, fields/borrows/returns, cross-region copies и OOM
destination preservation. Allocation/frame/reader/placement counters чистые.

5 vector и 10 POD List tests Windows GCC O0/O2 и WSL GCC12 ASan/UBSan с leak
detection зелёные. CLI smoke включает project check/build/run и quick-run:
[пример](../../examples/unicode-vectors/README.md) сочетает Vec2 List, Canvas и Text.
Старый explicit KR-049 repro тоже проходит; основной regression теперь активен
в unicode_vector_sources, не зависит от ignored/untracked audit fixtures.

## Оставшееся

Не включены: Symbol/Char/Color/Rect List, record/nested Lists, Task(List),
Channel payloads кроме Text, matrix/SIMD, C ABI, interrupts/embedded/debugger,
оставшиеся Text conversions/join/replace и child/static Memory adapters.
Interprocedural Memory.clear (KR-048) остаётся отдельным memory-safety вопросом,
не закрыт этой работой. Конструкции вроде my.values.push(...) всё ещё ограничены
текущим парсером: используйте локальный List и присваивание поля обратно;
стоимость такой value-copy явная. Полный language suite и HTML build не запускались.

Итог checkpoint: 9 lib tests, 92 соседних Canvas/container/control/numeric/
record/unit tests и 10 CLI gates зелёные. Новые 15 tests прошли также ASan/UBSan
с leak detection в WSL; новый CLI пример дополнительно проверен через Linux CLI.
Clippy -D warnings, docs consistency и 3 Unicode doc-link checks чистые.
Установленный Windows CLI пересобран, пример проходит format --check.
