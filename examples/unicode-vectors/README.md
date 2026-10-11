# Unicode: векторы и value-copy списков

```sh
skadi quick-run examples/unicode-vectors/main.skd
```

В директории примера также работают `skadi check`, `skadi build`, `skadi run`.
Canvas используется без окна: этот smoke не зависит от display server.

```text
Points: 3
Direction: 0.600000|0.800000
First: 5.500000|6.000000
Snapshot: 4.000000|4.000000
```

Список хранит Vec2 непосредственно в слотах. Присваивание `snapshot = positions`
создаёт самостоятельную копию: последующее обновление позиций её не меняет.
Индекс и замена элемента не выделяют heap memory; push может увеличить backing
array. Векторы имеют f32-компоненты; normalize сохраняет направление и на очень
больших/малых конечных масштабах. Название рисуется новым Unicode Text API.
