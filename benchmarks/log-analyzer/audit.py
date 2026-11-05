"""Stage timings and runtime work budgets; no changes to the analyzer algorithm."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import time

import run as reference


def command(args, cwd, env=None):
    start = time.perf_counter_ns()
    result = subprocess.run(list(map(str, args)), cwd=cwd, env=env,
                            capture_output=True, text=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f"{args}\n{result.stdout}\n{result.stderr}")
    return result.stdout, time.perf_counter_ns() - start


def parse(text):
    report, timers, costs = [], {}, {}
    kernel = None
    for line in text.splitlines():
        if line.startswith("audit_time="):
            stage, ns = map(int, line.split("=", 1)[1].split(","))
            assert ns >= 0
            timers[stage] = ns
        elif line.startswith("audit_cost="):
            stage, *values = map(int, line.split("=", 1)[1].split(","))
            costs[stage] = values
        elif line.startswith("kernel_ns="):
            kernel = int(line.split("=", 1)[1])
        else:
            report.append(line)
    return report, timers, costs, kernel


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path,
                        default=reference.REPO / "target/log-analyzer-audit/current")
    parser.add_argument("--sizes", nargs="+", type=int, default=[1000, 10000, 100000])
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--cc", default="gcc")
    parser.add_argument("--skip-export", action="store_true")
    parser.add_argument("--baseline", type=Path, help="Pair current timing runs with a previous capture")
    options = parser.parse_args()
    if options.repetitions < 3 or any(n < 1 or n > 1000000 for n in options.sizes):
        parser.error("Use at least 3 repetitions and sizes 1..1000000")
    root = options.output.resolve()
    root.mkdir(parents=True, exist_ok=True)
    if not options.skip_export:
        env = dict(os.environ, SKADI_LOG_AUDIT_DIR=str(root), SKADI_REQUIRE_NATIVE_TESTS="1")
        print("Exporting current Unicode builds and running native smoke...", flush=True)
        command(["cargo", "test", "--test", "log_analyzer_cost_contracts"], reference.REPO, env)
    stages = (root / "stages.txt").read_text().splitlines()
    metrics = (root / "metrics.txt").read_text().splitlines() + ["live_start", "live_end", "peak_live"]
    binaries = {}
    libs = ["-lm", "-lshell32"] if os.name == "nt" else ["-lm", "-pthread"]
    for name in ("normal", "timing", "probe"):
        exe = root / (name + reference.SUFFIX)
        command([options.cc, "-std=gnu11", "-O2", root / f"{name}.c", "-o", exe, *libs], root)
        binaries[name] = exe
    reference.BUILD = root / "validation"
    reference.BUILD.mkdir(exist_ok=True)
    checks = reference.verify({"skadi": binaries["normal"]})
    print(f"Independent oracle: {checks} checks passed.", flush=True)
    rows, counters, totals, inputs = [], [], [], {}
    paired = []
    baseline = options.baseline.resolve() if options.baseline else None
    if baseline:
        old = json.loads((baseline / "metadata.json").read_text(encoding="utf-8"))
        current_hash = hashlib.sha256((reference.ROOT / "analyzer.skd").read_bytes()).hexdigest()
        assert old["source_sha256"] == current_hash, "Baseline uses another analyzer algorithm"
        assert old["stages"] == stages, "Baseline has different stage boundaries"
    for n in options.sizes:
        for profile in ("repeated", "unique", "mixed"):
            label = f"{profile}-{n}"
            data = reference.dataset(n, profile)
            inputs[label] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
            path = root / f"{label}.log"
            path.write_bytes(data)
            expected = reference.oracle(data, 1)
            for name, exe in binaries.items():
                samples = []
                for sample in range(options.repetitions + 1 if name != "probe" else 1):
                    text, wall = command([exe, path, "1"], root)
                    report, timers, costs, kernel = parse(text)
                    assert report == expected, (name, label, report, expected)
                    assert kernel is not None
                    if name == "probe":
                        assert set(costs) == set(range(len(stages)))
                        for i, values in costs.items():
                            assert len(values) == len(metrics)
                            counters.append(dict(dataset=label, stage=stages[i],
                                                 **dict(zip(metrics, values))))
                    elif sample:
                        samples.append((wall, kernel))
                        if name == "timing":
                            assert set(timers) == set(range(len(stages)))
                            for i, ns in timers.items():
                                rows.append(dict(dataset=label, stage=stages[i], sample=sample, ns=ns))
                if samples:
                    totals.append(dict(dataset=label, build=name,
                                       wall_ns=statistics.median(s[0] for s in samples),
                                       kernel_ns=statistics.median(s[1] for s in samples)))
            print(f"{label}: verified", flush=True)
            if baseline:
                for sample in range(options.repetitions + 1):
                    order = ("before", "after") if sample % 2 else ("after", "before")
                    for phase in order:
                        exe = (baseline if phase == "before" else root) / ("timing" + reference.SUFFIX)
                        text, _ = command([exe, path, "1"], root)
                        report, timers, _, _ = parse(text)
                        assert report == expected
                        assert len(timers) == len(stages)
                        if sample:
                            paired.extend(dict(dataset=label, phase=phase, stage=stages[i],
                                               sample=sample, ns=ns) for i, ns in timers.items())
    for file, records in [("stages.csv", rows), ("costs.csv", counters), ("totals.csv", totals)]:
        with (root / file).open("w", newline="", encoding="utf-8") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(records[0]))
            writer.writeheader()
            writer.writerows(records)
    if paired:
        with (root / "paired.csv").open("w", newline="", encoding="utf-8") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(paired[0]))
            writer.writeheader()
            writer.writerows(paired)
    metadata = dict(
        git_head=command(["git", "rev-parse", "HEAD"], reference.REPO)[0].strip(),
        git_status=command(["git", "status", "--porcelain"], reference.REPO)[0],
        compiler=command([options.cc, "--version"], root)[0],
        source_sha256=hashlib.sha256((reference.ROOT / "analyzer.skd").read_bytes()).hexdigest(),
        c_sha256={name: hashlib.sha256((root / f"{name}.c").read_bytes()).hexdigest() for name in binaries},
        exe_sha256={name: hashlib.sha256(exe.read_bytes()).hexdigest() for name, exe in binaries.items()},
        script_sha256={name: hashlib.sha256((reference.ROOT / name).read_bytes()).hexdigest()
                       for name in ("audit.py", "run.py")},
        inputs=inputs,
        oracle_checks=checks, sizes=options.sizes, repetitions=options.repetitions,
        stages=stages, metrics=metrics,
        note="Timers have no cost probes. Probe times are not reported. Windows OS allocations are excluded.",
    )
    (root / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Results: {root}")


if __name__ == "__main__":
    main()
