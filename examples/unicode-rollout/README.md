# Unicode rollout smoke

Текущий CLI backend: Text snapshot через Channel, UTF-8/NUL file roundtrip,
Path List enumeration и checked args. Не требует Skadi.toml.

Из выбранной рабочей директории:

```sh
skadi quick-run /path/to/repository/examples/unicode-rollout/main.skd -- one two
```

Создает `unicode-roundtrip.bin` в рабочей директории. Результат:

```text
Snapshot bytes: 13
Roundtrip: true
File listed: true
Arguments: 2
```

Len пока измеряет bytes. Source Task, scalar Text API и другие неподключенные
формы этим примером не объявляются готовыми. [Статус](../../docs/SKADI_UNICODE_ROLLOUT_RU.md).
