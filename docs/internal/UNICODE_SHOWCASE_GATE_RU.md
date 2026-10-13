# Unicode: maintained showcase gate

Checkpoint 2026-10-14. Все 19 benchmark/showcase программ используют действующую
поверхность языка. Args/read имеют обязательный on error; дерево и directory
helpers используют Path/Path List без неявного превращения пути в Text.
Directory output больше не содержит заглушек вместо имён. Empty needle в
find-count отклоняется явно, а не оставляет бесконечный цикл. File byte count
использует byte_len, не scalar len. Все файлы прошли canonical formatter.

## Исполнение

run_showcase.ps1 и run_showcase.sh создают небольшие project manifests в
target/showcase-cli и вызывают установленный skadi check/build. Source entry
относительный; пользовательские paths не попадают в постоянные manifests.
Smoke всегда rebuild, проверяет runtime exit code и не запускает stale binary
после frontend/toolchain failure. Сохраняются working directories/arguments
существующего набора. Raw compiler driver не участвует в этих скриптах.

Whole-set build/smoke прошёл в Windows и WSL. CLI process test дополнительно
проверяет все 19 программ через format/check/build, project execution и
quick-run. Проверяются реальные результаты: tree directories, counts,
сортировка/списковые итерации, workers, nominal units, Canvas checksum и File
report. Args scenarios используют built executable или quick-run: project
run пока принимает только build options, без program-argument separator.

## Разделение проверок

- showcase_programs: 19 shape/style checks текущего Unicode frontend/ABI,
  без привязки к generated temporary names или byte-Text owners.
- showcase_builds: все 19 source programs компилируются в native binaries новым
  backend; Windows argv boundary линкуется с shell32.
- codegen_e2e: showcase helpers используют новый backend; input sorting сохраняет
  poisoning freed allocations и дополнительно проверяет Unicode scalar lengths.
- tools/skadi-cli/tests/showcases.rs: process-level coverage текущей сборки CLI,
  независимо от версии skadi в PATH. Файлы и output fixtures изолированы.

Full compiler pass обнаружил stale expectations в reference/toolbox cleanup,
literal-vs-argument diagnostic stage и mixed builtin runner. Они исправлены
без отключения тестов. Unicode-only builtins направлены в Unicode backend;
остальные historical reference fixtures остались явно reference. SC-SEM-020
проверяет literal range; SC-SEM-032 отдельно проверяет переменную неверного типа.

Этот checkpoint закрывает maintained benchmark flow, но не подменяет весь
release gate: общий compiler pass повторяется после обновления fixtures;
package/install, остальные проекты и окончательная docs synchronization
проверяются отдельно. Hardware smoke не заявляется.

Повторный полный compiler pass: **1302 passed, 0 failed** в WSL с required
native tests. Пять explicit ignored audit/SDK cases не выдаются за этот pass:
закрытые KR-048/049 исходные repro отдельно перепроверены ASan/UBSan,
а ESP-IDF compile был проверен отдельным SDK gate. Full Windows CLI suite
и whole-set CLI test также прошли. Остались final docs/project/package audits.
