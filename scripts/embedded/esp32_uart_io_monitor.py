"""Exercise UART RX while validating every concurrent Skadi output row."""
import argparse
from collections import Counter
import pathlib
import re
import json
import os
import threading
import time
import serial


def validate(raw, expected_batches=0):
    text = raw.decode("utf-8", errors="replace")
    expected = ["UART_RX_TIMEOUT_OK=true", "SKADI_UART_IO_PASS", "UART_OUTPUT_TOTAL=1500"]
    expected += [f"UART_RX_CASE={case} ok=true" for case in range(7)]
    missing = [marker for marker in expected if marker not in text]
    if expected_batches:
        pauses = Counter(re.findall(r"^UART_BATCH_PAUSE=(\d+) rows=(\d+)\r?$", text, re.MULTILINE))
        resumes = re.findall(r"^UART_BATCH_RESUME=(\d+) pause_ns=(\d+)\r?$", text, re.MULTILINE)
        for batch in range(1, expected_batches + 1):
            if pauses[str(batch), str(batch * 60)] != 1:
                missing.append(f"batch {batch}: missing/duplicate pause")
            durations = [int(ns) for index, ns in resumes if int(index) == batch]
            if len(durations) != 1 or durations[0] < 2_000_000_000:
                missing.append(f"batch {batch}: missing/duplicate/early resume")
    rows = Counter()
    malformed = []
    for line in text.splitlines():
        if "UART_ROW" not in line:
            continue
        match = re.fullmatch(r"UART_ROW id=([123]) seq=(\d+) text=Я中🙂 check=(\d+)", line)
        if not match:
            malformed.append(line)
            continue
        worker, sequence, checksum = map(int, match.groups())
        if not 0 <= sequence < 500 or checksum != worker * 10000 + sequence:
            malformed.append(line)
        rows[worker, sequence] += 1
    absent = sum(rows[worker, sequence] != 1 for worker in range(1, 4) for sequence in range(500))
    application = text.partition("SKADI_UART_IO_START")[2]
    fatal = any(marker in application for marker in (
        "SKADI_UART_IO_FAIL", "Guru Meditation", "abort()", "assert failed",
        "rst:0x", "task_wdt:", "Brownout", "Stack canary",
    ))
    return missing, malformed, absent, fatal


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="/dev/ttyS1")
    parser.add_argument("--log", default="uart-io.log")
    parser.add_argument("--seconds", type=float, default=120)
    parser.add_argument("--expect-batches", type=int, default=0, help="Validate this many synchronized 2s batch gaps")
    args = parser.parse_args()
    raw = bytearray()
    fragments = [b"PING\n", "Я中🙂".encode()[:1], "Я中🙂".encode()[1:4],
                 "Я中🙂".encode()[4:] + b"\n", b"\n", b"CRLF\r\n",
                 b"\xff\n", b"X" * 96 + b"\n", b"LAST\n"]
    tx_state = {"fragments": 0, "write_ms": [], "error": None}
    start_tx = threading.Event()
    stop_tx = threading.Event()
    finished_at = None
    max_read_gap = 0
    max_receive_queue = 0
    receive_stalls = []
    with serial.Serial(args.port, 115200, timeout=0.05, write_timeout=2, exclusive=True) as uart:
        uart.reset_input_buffer()
        def transmit():
            while not start_tx.wait(0.1):
                if stop_tx.is_set():
                    return
            for fragment in fragments:
                if stop_tx.wait(0.1):
                    return
                started = time.monotonic()
                try:
                    written = uart.write(fragment)
                    if written != len(fragment):
                        raise RuntimeError("short UART write")
                except Exception as error:
                    tx_state["error"] = str(error)
                    return
                tx_state["write_ms"].append((time.monotonic() - started) * 1000)
                tx_state["fragments"] += 1
        sender = threading.Thread(target=transmit, name="uart-test-transmit")
        sender.start()
        print("UART READY: release IO0 and reboot ESP32", flush=True)
        deadline = time.monotonic() + args.seconds
        last_read = time.monotonic()
        try:
            while time.monotonic() < deadline:
                queued = uart.in_waiting
                max_receive_queue = max(max_receive_queue, queued)
                # Drain available bytes immediately rather than waiting to fill 4096 bytes.
                chunk = uart.read(max(1, min(queued, 65536)))
                now = time.monotonic()
                gap = now - last_read
                max_read_gap = max(max_read_gap, gap)
                queue_after = uart.in_waiting
                max_receive_queue = max(max_receive_queue, queue_after)
                if gap > 0.1:
                    receive_stalls.append({"monotonic": now, "gap_ms": round(gap * 1000, 2),
                                           "queue_before": queued, "queue_after": queue_after,
                                           "read_bytes": len(chunk)})
                last_read = now
                raw.extend(chunk)
                if not start_tx.is_set() and b"SKADI_UART_IO_START" in raw:
                    start_tx.set()
                recent = raw[-(len(chunk) + 64):]
                if finished_at is None and any(marker in recent for marker in (b"SKADI_UART_IO_PASS", b"SKADI_UART_IO_FAIL")):
                    finished_at = time.monotonic() + 5
                if finished_at is not None and time.monotonic() >= finished_at:
                    break
        finally:
            stop_tx.set()
            sender.join(3)
            if sender.is_alive():
                raise RuntimeError("UART sender did not stop")
    pathlib.Path(args.log).write_bytes(raw)
    missing, malformed, absent, fatal = validate(raw, args.expect_batches)
    next_fragment = tx_state["fragments"]
    print(f"UART IO: fragments={next_fragment}, missing_markers={missing}, malformed_rows={len(malformed)}, missing_or_duplicate_rows={absent}, fatal={fatal}")
    for line in malformed[:5]:
        print(f"MALFORMED: {line}")
    passed = next_fragment == len(fragments) and not (missing or malformed or absent or fatal or tx_state["error"])
    report = {"pass": passed, "fragments": next_fragment, "missing_markers": missing,
              "expected_batch_gaps": args.expect_batches,
              "malformed_rows": len(malformed), "missing_or_duplicate_rows": absent,
              "fatal": fatal, "max_read_gap_ms": round(max_read_gap * 1000, 2),
              "max_receive_queue_bytes": max_receive_queue, "receive_stalls": receive_stalls,
              "tx_write_ms": tx_state["write_ms"], "tx_error": tx_state["error"],
              "scheduler": os.sched_getscheduler(0), "priority": os.sched_getparam(0).sched_priority}
    pathlib.Path(args.log).with_suffix(".json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps(report), flush=True)
    print("Hardware UART IO PASS" if passed else "Hardware UART IO FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
