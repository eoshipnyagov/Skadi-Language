"""Bounded BeagleBone RAM/latency checks; all diagnostics stay in tmpfs."""
import argparse
import json
import os
import pathlib
import re
import subprocess
import time


def kernel_log():
    result = subprocess.run(["dmesg"], capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seconds", type=float, default=120)
    parser.add_argument("--directory", type=pathlib.Path, default=pathlib.Path("/dev/shm/skadi-bbb-health"))
    args = parser.parse_args()
    directory = args.directory.resolve()
    if pathlib.Path("/dev/shm") not in directory.parents or args.seconds <= 0:
        parser.error("Use a subdirectory of /dev/shm and a positive duration")
    directory.mkdir(parents=True, exist_ok=True)
    before = kernel_log()
    (directory / "kernel-before-probe.log").write_text(before)
    size = 16 * 1024 * 1024
    memory = bytearray(size)
    for pattern in (0x00, 0xFF, 0xAA, 0x55, 0x11, 0x88):
        memory[:] = bytes([pattern]) * size
        expected = bytes([pattern]) * (1024 * 1024)
        for offset in range(0, size, len(expected)):
            if memoryview(memory)[offset:offset + len(expected)] != expected:
                raise RuntimeError(f"RAM pattern mismatch: pattern={pattern} offset={offset}")
    del memory, expected
    print("RAM_PATTERN_PASS: 16 MiB, 6 patterns", flush=True)
    started = time.monotonic()
    last = started
    gaps = []
    stalls = []
    while time.monotonic() - started < args.seconds:
        time.sleep(0.005)
        now = time.monotonic()
        gap_ms = (now - last) * 1000
        gaps.append(gap_ms)
        if gap_ms > 50:
            stalls.append({"monotonic": now, "gap_ms": gap_ms})
        last = now
    ended = time.monotonic()
    after = kernel_log()
    (directory / "kernel-after-probe.log").write_text(after)
    mmc_events = []
    for line in after.splitlines():
        match = re.match(r"\[\s*(\d+\.\d+)\]", line)
        if match and started <= float(match[1]) <= ended and "mmc" in line.lower():
            mmc_events.append(line)
    ordered = sorted(gaps)
    result = {"ram_pattern_pass": True, "ram_test_MiB": 16, "patterns": 6,
              "scheduler": os.sched_getscheduler(0), "priority": os.sched_getparam(0).sched_priority,
              "start_monotonic": started, "end_monotonic": ended, "samples": len(gaps),
              "requested_sleep_ms": 5, "maximum_gap_ms": max(gaps),
              "p99_gap_ms": ordered[int((len(ordered) - 1) * 0.99)],
              "stalls_over_50ms": stalls, "mmc_events_in_window": mmc_events}
    (directory / "latency-ram.json").write_text(json.dumps(result, indent=2))
    print(json.dumps(result), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
