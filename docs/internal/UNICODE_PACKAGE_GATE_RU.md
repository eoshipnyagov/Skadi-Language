# Unicode: package/install checkpoint

Checkpoint 2026-10-14. Проверена упаковка текущего default Unicode CLI для
Windows x64 и Linux x64. Это локальная acceptance, не публикация релиза и не
результат новой проверки macOS/ARM runners.

## Реальные архивы

- Windows MSVC release ZIP: checksum rejection, install/reinstall, canonical
  skadi и compatibility name, quick-run, new/check/format/build/run/doctor/
  target list и Canvas input project compile прошли. После uninstall удалены
  принадлежащие installer binaries и manifest; user projects сохранены.
- Linux static-musl release tar.gz: те же базовые CLI flows, checksum rejection,
  повторная установка и uninstall прошли. Отдельный isolated HOME подтверждает
  единственный installer-owned PATH block после upgrade и его удаление.
- Source C compiler остаётся отдельным host toolchain. Smoke использовал GCC,
  не обещает работу build/run без C-компилятора. Cargo для установленного CLI
  и этих пользовательских flows не понадобился.

## Найденная и устранённая packaging-проблема

Локальный Ubuntu musl-gcc driver добавлял PT_INTERP к Rust musl executable,
несмотря на bundled runtime. Этот artifact падал уже на --version и требовал
OS loader. Он не был переименован или принят как portable package.

Системный GCC с Rust self-contained musl target дал настоящий static PIE,
без PT_INTERP и DT_NEEDED, с успешным version/install smoke. Release workflow
использует этот linker. Archive builder проверяет ELF64 architecture и
program headers, отклоняет loader/shared-library dependencies и truncated
headers. Static PIE с PT_DYNAMIC без DT_NEEDED разрешён. Guard покрыт unit
tests, в том числе refusal до создания архива.

Проверки архивной структуры используют явные synthetic ELF fixtures; они не
выдаются за запуск настоящего CLI. Реальные package smoke выполняются отдельно.

Общая restoration/integration ещё требует final docs/maintained-project audit.
SDK compile и hardware execution, а также локальные и CI platform checks
остаются разными видами evidence.
