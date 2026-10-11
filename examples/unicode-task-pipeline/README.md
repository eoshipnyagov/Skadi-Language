# Unicode task pipeline

Пять настоящих Task(Text), shared Channel(Text), UTF-8/NUL payload, owning results
в Text List, draining после close и cooperative stop. Один файл, без manifest.

```sh
skadi quick-run examples/unicode-task-pipeline/main.skd
```

Запуск из корня репозитория. Пример не открывает окон и не создает файлов.

```text
Completed: 5
Unicode result bytes: 11
Messages: 5
Cancellation: stopped
```

Порядок завершения задач/сообщений не фиксирован; итоговые счетчики фиксированы.
Task owner обязательно закрывается wait. Stop — запрос, не принудительное убийство.
