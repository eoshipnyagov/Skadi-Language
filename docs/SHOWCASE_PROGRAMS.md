# Каталог запускаемых примеров

Примеры находятся в исходном репозитории Skadi в `benchmarks/` и `examples/`.
Готовый CLI и каталог примеров — разные части: для команд ниже получите
репозиторий и откройте его корень, где находятся каталоги `benchmarks`,
`examples` и `tools`. Для начала работы с самим CLI см. [первый запуск](getting-started.md).

## Первый пример: структура с методами

Для desktop нужны `skadi` и C-компилятор. Из корня репозитория:

```text
skadi quick-run benchmarks/bench_06_struct_account.skd
```

Ожидаемый вывод программы:

```text
100
125
85
Alice:
```

Откройте исходник: структура Account хранит баланс и владельца, методы меняют
баланс, а `output` печатает результаты. Пример не требует внешних входных данных.

## Выбрать тему

| Задача | Пример | Перед запуском |
|---|---|---|
| Структуры и методы | `benchmarks/bench_06_struct_account.skd` | Основы языка |
| Списки структур | `benchmarks/bench_07_struct_list.skd` | Списки и структуры |
| Вывод List, main и сброс Memory | `examples/list-output/` | `output(List)`, `Memory.reset()` и обычный `clear()` |
| Причины ошибок и сохранение значений | `examples/error-details/` | `on error failure`, ErrorInfo и ErrorCode |
| Математика | `benchmarks/bench_09_math_navigation.skd` | Числа и углы |
| Векторы | `benchmarks/bench_16_vector_navigation.skd` | Векторы |
| Рисовать без окна | `benchmarks/bench_17_canvas_palette.skd` | Canvas; результат проверяется checksum |
| Передать Canvas через move | `examples/ownership/01_move_canvas_factory.skd` | Владение ресурсами |
| Несколько workers | `examples/concurrency/01_five_workers.skd` | Задачи и каналы |
| Остановка и таймауты | `examples/concurrency/03_cancel_blocked_channel.skd`, `04_timed_channel.skd`, `05_timed_task_wait.skd` в той же папке | Остановка и таймауты |
| Окно и клавиатура/мышь | `examples/canvas-input/` | Windows, Canvas |
| 3D-рейкаст на Canvas | `examples/canvas-minecraft/` | Canvas, окно, ввод |
| Растровый текст и кириллица | `examples/canvas-text/` | Windows для окна; рисование также headless |
| Подключить C | `examples/c-abi/` | C ABI, native C toolchain |
| Локальные пакеты | `examples/packages/` | Модули; выберите приложение по README примера |
| ESP32 | `examples/embedded-esp32-blink/`, `examples/embedded-esp32-gpio/` | ESP-IDF; для flash нужна плата |

## Файл или проект

Отдельный `.skd` запускайте через `skadi quick-run путь/к/файлу.skd`.
Для примера с собственным `Skadi.toml` перейдите в его папку:

```text
cd examples/c-abi
skadi check
skadi run
```

ESP32 использует [embedded-команды](embedded.md), а не desktop `run`.
Примеры обработки файлов и каталогов требуют fixtures и аргументов; точные
команды и полный перечень 19 showcase-программ находятся в
[обслуживании набора](../internal/showcase-maintenance.md).

## Дальше

[Короткие примеры](language-examples.md) показывают отдельные конструкции.
Подробные правила ищите в [темах справочника](language-quick-reference.md).
