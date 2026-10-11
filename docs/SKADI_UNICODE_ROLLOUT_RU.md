# Текущий переход CLI на Unicode Text

Обновлено: 2026-10-11. Это состояние сборки из текущих исходников,
не обещание полного набора возможностей опубликованного релиза.

**CLI использует новый Unicode carrier backend по умолчанию.** Решение принято
на этапе разработки языка: неподдержанные формы временно отклоняются, а не
компилируются через старый backend. Автоматического fallback и смешивания двух
Text ABI внутри программы нет.

Один путь используется командами check/build/run/quick-run/analyze и frontend
actions TUI. Обычное format работает независимо от codegen и не превращает
неподдержанную форму в поддержанную. Doctor проверяет окружение, не полноту языка.

## Что можно запускать сейчас

- Int/Bool, строгий UTF-8 Text с сохранением NUL, отдельный Path.
- Функции, if/while/loop, базовая Int арифметика и сравнения.
- Text/Path List, push/pop/index, iterate, value/view/edit параметры.
- Обычные структуры, поля, методы, borrowed receiver и owned результаты.
- Danger/on error, ErrorCode, Memory placement и cleanup.
- Checked read/input/args/fs.list; file write, fs.join/is_dir и owning File.
- Channel(Text), send/receive/try_send, timed operations, close и move.
- Task(Text/Path/Int/Bool/Float/Duration), value-safe struct/POD tasks, run/wait/stop,
  stopping и timed wait; [контракт](internal/TEXT_UNICODE_TASKS_RU.md).
- Float, Vec2/Rect/Color и Canvas с text/measure_text; desktop Window presenter.
- Поддержанные формы в импортированных модулях, aliases и local dependencies.

Новый project template использует только этот участок: greeting и Text List
этапов check/build/run. Обычный new -> check -> build -> run остается рабочим.

```skadi
new Text value = "Я\0中"
output(write("data.txt", value))
new Text restored = read("data.txt") on error { return 1 }
output(restored)
```

Read/input/args/fs.list требуют on error; invalid UTF-8 не заменяется на U+FFFD
и не становится пустым успешным Text. Fs.list возвращает Path List имен
относительно directory, fs.join — Path. Переменные Text и Path не смешиваются
неявно; OS paths с NUL отвергаются.

## Что временно недоступно

Новый backend явно отказывает для еще не перенесенных forms/types/builtins:
Fixed-width numeric surface, math/Angle/ByteSize и остальные vector forms,
Symbol source lowering, других List/Channel payload types, external C ABI,
неподдержанных task payload/entry forms, части Memory forms и остальных встроенных операций.
Это миграционный долг, не отмена этих частей дизайна языка.

Embedded/cross-target codegen и debugger probes тоже пока не подключены:
SC-CG-303 сообщает unsupported target/debug mode. Другие неподдержанные формы
дают SC-CG-301. Check не обещает успешную сборку формы, которую codegen отклоняет.

Source map у нового backend еще не реализован: build metadata может содержать
пустой debug map, debugger отказывает явно. Старые probes/map не подставляются
к новому generated C.

## Unicode API еще не завершен

Переключено **хранение и владение**, не весь символьный API. Len(Text) пока
измеряет bytes: len("Я") == 2. Индексация/итерация самого Text, scalar len,
byte_len, slice/find, split/join/replace и conversions переносим следующими
участками. Нельзя считать их готовыми только по наличию native helpers.

Обычные процессы CLI получают новый carrier целиком. Legacy Rust codegen API
остается для внутренних reference tests; он не является запасным маршрутом CLI.
Ранние legacy feature tests сохраняются отдельно от новых CLI rollout gates.

Полный список проверенной поверхности и оставшихся этапов:
[журнал миграции](internal/TEXT_UNICODE_MIGRATION_RU.md).
Task captures/results уже подключены. Следующие участки: оставшиеся type/builtin
surfaces и единый символьный Text API.
