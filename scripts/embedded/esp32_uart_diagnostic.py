"""Run selectable ESP32 UART diagnostics without reflashing each stage."""
import argparse
from collections import Counter
import fcntl
import json
import pathlib
import re
import struct
import time
import serial


def counters(uart):
    buf = bytearray(80)
    try:
        fcntl.ioctl(uart.fileno(), 0x545D, buf, True)
        return dict(zip(("cts", "dsr", "rng", "dcd", "rx", "tx", "frame",
                         "overrun", "parity", "brk", "buf_overrun"), struct.unpack_from("11i", buf)))
    except OSError:
        return {}


def validate(raw, mode):
    text = raw.decode("utf-8", errors="replace")
    rows = Counter()
    malformed = []
    for line in text.splitlines():
        if "DIAG_ROW" not in line:
            continue
        match = re.fullmatch(r"DIAG_ROW mode=(\d) id=([123]) seq=(\d+) text=Я中🙂 check=(\d+)", line)
        if not match:
            malformed.append(line)
            continue
        actual, worker, sequence, checksum = map(int, match.groups())
        limit = 1500 if mode < 3 else 500
        if actual != mode or sequence >= limit or checksum != worker * 10000 + sequence or (mode < 3 and worker != 1):
            malformed.append(line)
            continue
        rows[worker, sequence] += 1
    expected = [(1, sequence) for sequence in range(1500)] if mode < 3 else [
        (worker, sequence) for worker in range(1, 4) for sequence in range(500)]
    absent = sum(rows[pair] != 1 for pair in expected)
    ended = re.search(rf"DIAG_END mode={mode} count=1500 ok=true ns=(\d+)", text)
    fatal = any(marker in text for marker in ("Guru Meditation", "abort()", "assert failed", "rst:0x", "task_wdt:", "Brownout", "Stack canary"))
    return {"mode": mode, "pass": bool(ended) and not (malformed or absent or fatal),
            "malformed_rows": len(malformed), "missing_or_duplicate_rows": absent,
            "examples": malformed[:3], "elapsed_ns": int(ended[1]) if ended else None,
            "fatal": fatal}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="/dev/ttyS1")
    parser.add_argument("--directory", type=pathlib.Path, default=pathlib.Path("diagnostic"))
    parser.add_argument("--modes", default="1,2,3,4")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--already-ready", action="store_true")
    args = parser.parse_args()
    args.directory.mkdir(parents=True, exist_ok=True)
    modes = [int(value) for value in args.modes.split(",")]
    if not modes or any(value not in (1,2,3,4) for value in modes) or args.rounds < 1:
        parser.error("modes must be 1..4 and rounds must be positive")
    results = []
    with serial.Serial(args.port, 115200, timeout=0.01, exclusive=True) as uart:
        uart.reset_input_buffer()
        print("UART READY: release IO0 and reboot ESP32", flush=True)
        boot = bytearray()
        deadline = time.monotonic() + 600
        while not args.already_ready and b"SKADI_UART_DIAG_READY" not in boot:
            boot.extend(uart.read(4096))
            if time.monotonic() > deadline:
                (args.directory / "boot.log").write_bytes(boot)
                raise SystemExit("ESP32 readiness timeout")
        (args.directory / "boot.log").write_bytes(boot)
        for trial in range(1, args.rounds + 1):
            for mode in modes:
                before = counters(uart)
                uart.write(str(mode).encode())
                raw = bytearray()
                deadline = time.monotonic() + 90
                last_read = time.monotonic()
                max_gap = 0
                while time.monotonic() < deadline:
                    chunk = uart.read(4096)
                    now = time.monotonic()
                    max_gap = max(max_gap, now - last_read)
                    last_read = now
                    raw.extend(chunk)
                    if re.search(rb"DIAG_END mode=" + str(mode).encode() + rb"[^\n]*\n", raw):
                        break
                (args.directory / f"round-{trial}-mode-{mode}.log").write_bytes(raw)
                result = validate(raw, mode)
                after = counters(uart)
                result.update(round=trial, bytes=len(raw), max_read_gap_ms=round(max_gap * 1000, 2),
                              uart_delta={key: after[key] - before[key] for key in before if key in after})
                results.append(result)
                (args.directory / "results.json").write_text(json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8")
                print(json.dumps(result, ensure_ascii=False), flush=True)
        # Leave firmware available for additional command-driven tests.
        print("DIAGNOSTIC_COMPLETE", flush=True)
    return 0 if all(result["pass"] for result in results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
