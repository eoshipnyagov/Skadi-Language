"""Build, verify and benchmark with Python's standard library only."""
from __future__ import annotations

import argparse
import csv
import ctypes
from datetime import datetime, timedelta, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import time

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent.parent
BUILD = ROOT / "build"
DATA = ROOT / "data"
RESULTS = ROOT / "results"
REPORT = ROOT / "REPORT.md"
FLAGS = ["-std=c11", "-O2", "-DNDEBUG", "-s"]
if os.name == "nt":
    # _POSIX_C_SOURCE in manual C otherwise enables a static MinGW printf
    # implementation, while generated C defaults to native UCRT stdio.
    FLAGS.append("-D__USE_MINGW_ANSI_STDIO=0")
LIBS = ["-lm", "-lgdi32", "-luser32", "-lshell32"] if os.name == "nt" else ["-lm", "-pthread"]
SUFFIX = ".exe" if os.name == "nt" else ""


def command(args, cwd=ROOT):
    started = time.perf_counter_ns()
    completed = subprocess.run(list(map(str, args)), cwd=cwd, capture_output=True,
                               text=True, timeout=180, check=True)
    return completed.stdout, (time.perf_counter_ns() - started) / 1e6


def oracle(data: bytes, minimum: int):
    accepted = rejected = selected = total = maximum = 0
    levels = [0] * 4
    groups = {}
    for line in data.split(b"\n"):
        if not line:
            continue
        fields = line.split(b"|")
        if len(line) > 512 or len(fields) != 4 or not all(f.isdigit() for f in fields):
            rejected += 1
            continue
        stamp, source, level, value = map(int, fields)
        if stamp > 10**9 or source >= 4096 or level >= 4 or value > 10**6:
            rejected += 1
            continue
        accepted += 1
        if level < minimum:
            continue
        selected += 1
        total += value
        maximum = max(maximum, value)
        levels[level] += 1
        group = groups.setdefault(source, [0, 0, 0])
        group[0] += 1
        group[1] += value
        group[2] = max(group[2], value)
    lines = [f"accepted={accepted}", f"rejected={rejected}", f"selected={selected}",
             f"total={total}", f"maximum={maximum}", f"sources={len(groups)}"]
    lines += [f"level={level}:{count}" for level, count in enumerate(levels)]
    for source, group in sorted(groups.items(), key=lambda item: (-item[1][0], item[0]))[:10]:
        lines.append(f"top={source}:{group[0]}:{group[1]}:{group[2]}")
    return lines


def run(exe, path, minimum):
    output, wall_ms = command([exe, path, str(minimum)])
    lines = output.splitlines()
    timing = [line for line in lines if line.startswith("kernel_ns=")]
    if len(timing) != 1:
        raise AssertionError(f"Missing timer or runtime failure: {exe}: {output}")
    report = [line for line in lines if not line.startswith("kernel_ns=")]
    kernel_ms = int(timing[0].split("=", 1)[1]) / 1e6
    if kernel_ms < 0:
        raise AssertionError("Negative monotonic duration")
    return report, wall_ms, kernel_ms


def verify(executables):
    fixtures = [b"", b"\n\n", b"1|42|2|12\n2|42|3|20\n3|1|0|9\nbad",
                b"1000000000|4095|3|1000000", b"1|0|0|0\r\n",
                b"1||2|3\n1|2|3|4|5\n-1|2|3|4\n1|4096|0|1\n1|1|4|1\n",
                b"1000000001|0|0|0\n1|0|0|1000001\n99999999999999999999|0|0|0",
                b"0" * 506 + b"|0|0|0\n" + b"0" * 507 + b"|0|0|0\n",
                b"1|1|3|1000000\n" * 3000,  # i64 sums > 2^31
                b"\n" * 4090 + b"1|2|3|4\n1|3|3|4",  # cross-block record
                b"\n" * 4096, b"\n" * 4095 + b"x"]
    # Valid UTF-8 remains Text, but non-ASCII symbols are not log digits.
    fixtures += ["1|1|2|3\nЯ|1|2|3\n１|1|2|3\n1|2|3|4".encode("utf-8"),
                 b"x" * 4095 + "Я🙂\n1|2|3|4".encode("utf-8")]
    rng = random.Random(813)
    for _ in range(24):
        lines = []
        for _ in range(70):
            if rng.randrange(3):
                lines.append(f"{rng.randrange(1000)}|{rng.randrange(4200)}|{rng.randrange(5)}|{rng.randrange(1000100)}".encode())
            else:
                lines.append(bytes(rng.choice(b"0123456789|xyz \r\t") for _ in range(rng.randrange(60))))
        fixtures.append(b"\n".join(lines))
    checks = 0
    for index, data in enumerate(fixtures):
        path = BUILD / "verify.log"
        path.write_bytes(data)
        for minimum in range(4):
            expected = oracle(data, minimum)
            for name, exe in executables.items():
                actual, _, _ = run(exe, path, minimum)
                if actual != expected:
                    raise AssertionError(f"{name}, fixture {index}, level {minimum}:\n{actual}\n!=\n{expected}")
                checks += 1
    missing = BUILD / "does-not-exist.log"
    for exe in executables.values():
        for arguments, expected in [([], "error=usage"), ([missing, "0"], "error=open"),
                                    ([missing, "9"], "error=level"), ([missing, "00"], "error=level")]:
            output, _ = command([exe, *arguments])
            assert output.strip() == expected, output
            checks += 1
    return checks


def dataset(count, profile):
    rng = random.Random(20261007 + count)
    lines = []
    for index in range(count):
        source = rng.randrange(16 if profile == "repeated" else 4096)
        row = f"{index}|{source}|{rng.randrange(4)}|{rng.randrange(1000001)}"
        if profile == "mixed":
            if index % 20 == 0:
                row = "invalid|" + row
            elif index % 31 == 0:
                row = "0" * 200 + row
            elif index % 47 == 0:
                row = f"{index}|4096|0|1"
        lines.append(row)
    # No final LF: exercise EOF handling on every measured input.
    return "\n".join(lines).encode("ascii")


def memory_sample(exe, path, minimum):
    """Separate Windows run; peak counter sampled while process is alive."""
    if os.name != "nt":
        return None
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (name, ctypes.c_size_t) for name in ("peak_ws", "ws", "peak_paged", "paged",
                                                "peak_nonpaged", "nonpaged", "pagefile", "peak_pagefile")]
    query = ctypes.WinDLL("psapi").GetProcessMemoryInfo
    query.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
    query.restype = wintypes.BOOL
    process = subprocess.Popen([str(exe), str(path), str(minimum)], stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE)
    peak = 0
    deadline = time.monotonic() + 180
    while process.poll() is None:
        if time.monotonic() > deadline:
            process.kill()
            process.communicate()
            raise TimeoutError("Memory sampling timed out")
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        if query(wintypes.HANDLE(int(process._handle)), ctypes.byref(counters), counters.cb):
            peak = max(peak, counters.peak_ws)
        time.sleep(0.001)
    stdout, stderr = process.communicate()
    if process.returncode or b"kernel_ns=" not in stdout:
        raise RuntimeError(f"Memory run failed: {stdout!r} {stderr!r}")
    return peak or None


def source_metrics(path):
    raw = path.read_bytes()
    # This is a physical-line metric, deliberately not a cross-language token count.
    lines = raw.decode().splitlines()
    code = [line for line in lines if line.strip() and not line.lstrip().startswith(("//", "/*", "*"))]
    return {"bytes": len(raw), "physical_lines": len(lines), "nonblank_noncomment_lines": len(code),
            "sha256": hashlib.sha256(raw).hexdigest()}


def section_sizes(exe):
    try:
        output, _ = command(["size", "-A", exe])
        sections = {}
        for line in output.splitlines():
            columns = line.split()
            if len(columns) >= 3 and columns[0].startswith(".") and columns[1].isdigit():
                sections[columns[0]] = int(columns[1])
        return sections
    except (OSError, subprocess.SubprocessError):
        return {}


def summarize(rows, field):
    values = [row[field] for row in rows]
    quartiles = statistics.quantiles(values, n=4, method="inclusive")
    return {"median": statistics.median(values), "min": min(values), "max": max(values),
            "q1": quartiles[0], "q3": quartiles[2]}


def main():
    global RESULTS, REPORT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sizes", nargs="+", type=int, default=[1000, 10000, 100000])
    parser.add_argument("--repetitions", type=int, default=20)
    parser.add_argument("--warmups", type=int, default=3)
    parser.add_argument("--minimum-level", type=int, choices=range(4), default=1)
    parser.add_argument("--cc", default="gcc")
    parser.add_argument("--skip-toolchain-build", action="store_true")
    parser.add_argument("--skadi", help="Use this already-built Unicode CLI; skips toolchain build")
    parser.add_argument("--results-dir", help="Write a separate report without replacing previous results")
    options = parser.parse_args()
    if options.results_dir:
        RESULTS = Path(options.results_dir).resolve()
        REPORT = RESULTS / "REPORT.md"
    if options.repetitions < 4 or options.warmups < 0 or any(n <= 0 or n > 1000000 for n in options.sizes):
        parser.error("Use >=4 repetitions, >=0 warmups and sizes 1..1000000")
    for folder in (BUILD, DATA, RESULTS):
        folder.mkdir(parents=True, exist_ok=True)
    if not options.skip_toolchain_build and not options.skadi:
        print("Building current Unicode CLI (excluded from program build times)...", flush=True)
        command(["cargo", "build", "--release", "-p", "skadi-cli", "--bin", "skadi"], REPO)
    compiler = (Path(options.skadi).resolve() if options.skadi else
                REPO / "target" / "release" / ("skadi" + SUFFIX))
    executables = {name: BUILD / (name + SUFFIX) for name in ("c", "skadi")}
    generated = BUILD / "generated.c"
    compile_times = {"c": [], "skadi_cli_build": [], "skadi_native": []}
    for _ in range(3):
        _, prepared = command([compiler, "build", "--cc", options.cc], ROOT)
        generated.write_bytes((BUILD / "log_analyzer.c").read_bytes())
        if "typedef int32_t SkInt;" not in generated.read_text(encoding="utf-8"):
            raise RuntimeError("This comparison requires 32-bit Skadi Int, matching the C version")
        _, native = command([options.cc, generated, *FLAGS, "-o", executables["skadi"], *LIBS])
        _, c_time = command([options.cc, ROOT / "analyzer.c", *FLAGS, "-o", executables["c"], *LIBS])
        compile_times["c"].append(c_time)
        compile_times["skadi_cli_build"].append(prepared)
        compile_times["skadi_native"].append(native)
    checks = verify(executables)
    print(f"Independent oracle: {checks} checks passed.", flush=True)
    local_time = datetime.now(timezone(timedelta(hours=5)))
    metadata = {"date_local": local_time.date().isoformat(), "started_at": local_time.isoformat(),
                "platform": platform.platform(), "processor": platform.processor(),
                "python": platform.python_version(), "compiler": command([options.cc, "--version"])[0],
                "skadi_git_head": command(["git", "rev-parse", "HEAD"], REPO)[0].strip(),
                "skadi_git_status": command(["git", "status", "--porcelain"], REPO)[0],
                "skadi_compiler_sha256": hashlib.sha256(compiler.read_bytes()).hexdigest(),
                "flags": FLAGS, "libraries": LIBS, "options": vars(options), "oracle_checks": checks,
                "build_times_ms": compile_times,
                "source": {name: source_metrics(ROOT / ("analyzer.c" if name == "c" else "analyzer.skd"))
                           for name in executables},
                "generated_c": source_metrics(generated),
                "binary": {name: {"bytes": exe.stat().st_size, "sections": section_sizes(exe),
                                   "sha256": hashlib.sha256(exe.read_bytes()).hexdigest()}
                           for name, exe in executables.items()}}
    raw = []
    summaries = []
    scheduler = random.Random(90210)
    for count in options.sizes:
        for profile in ("repeated", "unique", "mixed"):
            label = f"{profile}-{count}"
            data = dataset(count, profile)
            if len(data) > 268435456:
                raise ValueError("Dataset exceeds the 256 MiB contract")
            path = DATA / (label + ".log")
            path.write_bytes(data)
            expected = oracle(data, options.minimum_level)
            for _ in range(options.warmups):
                order = list(executables)
                scheduler.shuffle(order)
                for name in order:
                    report, _, _ = run(executables[name], path, options.minimum_level)
                    assert report == expected, (name, label)
            for repetition in range(options.repetitions):
                order = list(executables)
                scheduler.shuffle(order)
                for order_index, name in enumerate(order):
                    report, wall_ms, kernel_ms = run(executables[name], path, options.minimum_level)
                    assert report == expected, (name, label, repetition)
                    raw.append({"dataset": label, "records": count, "bytes": len(data), "language": name,
                                "repetition": repetition, "order": order_index,
                                "wall_ms": wall_ms, "kernel_ms": kernel_ms})
            for name, exe in executables.items():
                rows = [row for row in raw if row["dataset"] == label and row["language"] == name]
                samples = [memory_sample(exe, path, options.minimum_level) for _ in range(3)]
                peaks = [value for value in samples if value is not None]
                kernel = summarize(rows, "kernel_ms")
                summaries.append({"dataset": label, "language": name, "records": count, "bytes": len(data),
                                  "input_sha256": hashlib.sha256(data).hexdigest(),
                                  "wall_ms": summarize(rows, "wall_ms"), "kernel_ms": kernel,
                                  "kernel_mib_s": len(data) / (1024**2) / (kernel["median"] / 1000),
                                  "sampled_peak_working_set_bytes": max(peaks) if peaks else None,
                                  "memory_samples_bytes": samples})
            pair = summaries[-2:]
            print(f"{label}: kernel C={pair[0]['kernel_ms']['median']:.3f} ms, "
                  f"Skadi={pair[1]['kernel_ms']['median']:.3f} ms", flush=True)
            # Checkpoint results so a later failure cannot erase completed measurements.
            (RESULTS / "results.json").write_text(json.dumps({"metadata": metadata, "summary": summaries},
                                                            indent=2), encoding="utf-8")
            with (RESULTS / "raw.csv").open("w", newline="", encoding="utf-8") as stream:
                writer = csv.DictWriter(stream, fieldnames=list(raw[0]))
                writer.writeheader()
                writer.writerows(raw)
    write_report(metadata, summaries)
    print(f"Report: {REPORT}", flush=True)


def write_report(metadata, summaries):
    lines = ["# C / Skadi: анализатор логов", "", f"Дата прогона: {metadata['date_local']} (Asia/Yekaterinburg).", "",
             "Это сравнение конкретных программ и текущего C backend, а не универсальный рейтинг языков.", "",
             f"Независимый Python-эталон: **{metadata['oracle_checks']} проверок**; "
             "каждый измеренный отчёт также проверен по эталону.", "",
             f"Компилятор: `{metadata['compiler'].splitlines()[0]}`. "
             f"Флаги обеих программ: `{' '.join(metadata['flags'])}`.", "",
             f"Платформа: {metadata['platform']}; CPU: {metadata['processor']}.", "",
             "В таблице медианы; межквартильный диапазон и все сырые запуски сохранены в results/.", "",
             "| Набор | C, ядро мс | Skadi, ядро мс | Skadi / C | C, весь запуск мс | Skadi, весь запуск мс |",
             "|---|---:|---:|---:|---:|---:|"]
    for c, skadi in zip(summaries[::2], summaries[1::2]):
        ratio = skadi["kernel_ms"]["median"] / c["kernel_ms"]["median"]
        lines.append(f"| {c['dataset']} | {c['kernel_ms']['median']:.3f} | {skadi['kernel_ms']['median']:.3f} "
                     f"| {ratio:.2f}× | {c['wall_ms']['median']:.3f} | {skadi['wall_ms']['median']:.3f} |")
    lines += ["", "| Размер | C | Skadi |", "|---|---:|---:|"]
    for title, category, key in [("EXE, байт", "binary", "bytes"), ("Исходник, байт", "source", "bytes"),
                                 ("Физические строки", "source", "physical_lines"),
                                 ("Непустые строки без строк комментариев", "source", "nonblank_noncomment_lines")]:
        lines.append(f"| {title} | {metadata[category]['c'][key]} | {metadata[category]['skadi'][key]} |")
    build = metadata["build_times_ms"]
    lines += ["", f"Медиана сборки C: {statistics.median(build['c']):.1f} мс; "
              f"CLI build: {statistics.median(build['skadi_cli_build']):.1f} мс; "
              f"повторная сборка generated C с O2: {statistics.median(build['skadi_native']):.1f} мс. "
              "CLI build уже включает native build; это не отдельное время frontend. "
              "Время сборки самого CLI исключено.", "",
              f"Сгенерированный C: {metadata['generated_c']['bytes']} байт.", "",
              "Память измерена отдельными запусками на Windows через PeakWorkingSetSize. "
              "Опрос раз в 1 мс может пропустить конец короткого процесса; значения являются нижней оценкой пика. "
              "Количество аллокаций не измеряется.", "",
              "| Набор | C, пик MiB | Skadi, пик MiB |", "|---|---:|---:|"]
    for c, skadi in zip(summaries[::2], summaries[1::2]):
        def mib(item):
            value = item["sampled_peak_working_set_bytes"]
            return f"{value / 1024**2:.2f}" if value is not None else "н/д"
        lines.append(f"| {c['dataset']} | {mib(c)} | {mib(skadi)} |")
    lines += ["", "Ограничения и точный контракт описаны в README.md. "
              "Удобство сопровождения и время добавления новой функции ещё не измерены.", ""]
    if metadata["platform"].startswith("Windows") and "-D__USE_MINGW_ANSI_STDIO=0" not in metadata["flags"]:
        lines += ["## Уточнение сравнения размера", "",
                  "В исходном прогоне настройки stdio различались несмотря на одинаковые флаги GCC: "
                  "`_POSIX_C_SOURCE` ручной C-версии включил `__USE_MINGW_ANSI_STDIO=1`, "
                  "сгенерированный C использовал значение 0. В C EXE попал статический форматтер MinGW "
                  "(`__mingw_pformat`, `__gdtoa` и вспомогательные функции). "
                  "Поэтому исходные 41472 против 28672 байт не доказывают преимущество Skadi.", "",
                  "Контрольная сборка обоих исходников с `-D__USE_MINGW_ANSI_STDIO=0`: "
                  "**C 17408 байт, Skadi 28672 байт**; секция `.text`: "
                  "**8464 против 18880 байт**. Независимый эталон подтвердил 296 проверок "
                  "этих контрольных EXE. Это дополнительная проверка размера, "
                  "полный прогон времени с новыми флагами не выполнялся.", "",
                  "Стенд теперь явно задаёт одинаковый режим stdio для обеих Windows-сборок. "
                  "Исходные результаты времени и сырые данные сохранены.", ""]
    REPORT.write_text("\n".join(lines), encoding="utf-8")


if __name__ == "__main__":
    main()
