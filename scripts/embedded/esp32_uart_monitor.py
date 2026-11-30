"""Capture the hardware smoke result on the BeagleBone UART."""

import argparse
import pathlib
import sys
import time

import serial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="/dev/ttyS1")
    parser.add_argument("--seconds", type=float, default=120)
    parser.add_argument("--log", default="uart-smoke.log")
    parser.add_argument("--scenario", choices=("uart", "pi", "modules"), default="uart")
    args = parser.parse_args()
    transcript = bytearray()
    grace_deadline = None
    with serial.Serial(args.port, 115200, timeout=0.2) as uart:
        uart.reset_input_buffer()
        print("UART READY: boot ESP32 with IO0 released", flush=True)
        deadline = time.monotonic() + args.seconds
        while time.monotonic() < deadline:
            data = uart.read(4096)
            if data:
                transcript.extend(data)
                print(data.decode("utf-8", errors="replace"), end="", flush=True)
                finished = any(marker in transcript for marker in (
                    b"SKADI_ESP32_SMOKE_PASS", b"SKADI_ESP32_SMOKE_FAIL",
                    b"SKADI_PI_PASS", b"SKADI_PI_FAIL",
                    b"SKADI_MODULES_PASS", b"SKADI_MODULES_FAIL",
                ))
                if grace_deadline is None and finished:
                    grace_deadline = time.monotonic() + 5
            if grace_deadline is not None and time.monotonic() >= grace_deadline:
                break
    text = transcript.decode("utf-8", errors="replace")
    pathlib.Path(args.log).write_text(text, encoding="utf-8")
    expected = [
        "SKADI_ESP32_SMOKE_START", "SKADI_TASK_RESULT=49",
        "SKADI_CHANNEL_SUM=42", "SKADI_CHANNEL_TIMEOUT=true",
        "SKADI_CLOCK_OK=true", "SKADI_INTERRUPT_RESULT=6",
        "SKADI_ESP32_SMOKE_PASS",
    ] + [f"SKADI_IRQ_TICK={tick}" for tick in range(1, 7)]
    if args.scenario == "pi":
        expected = [
            "SKADI_PI_START", "PI_SLEEP_OK=true", "PI_VALUES_OK=true",
            "PI_MAX_ACTIVE=3", "PI_CORE_MASK=3", "PI_INTERRUPT_RESULT=100",
            "PI_CLEANUP_DONE", "SKADI_PI_PASS",
        ] + [f"PI_TIMER_TICKS={tick}" for tick in range(10, 101, 10)] + [
            f"PI_WORKER_DONE id={worker}" for worker in range(1, 4)
        ]
    missing = [marker for marker in expected if marker not in text]
    if args.scenario == "modules":
        expected = [
            "SKADI_MODULES_START", "SKADI_MODULES_PASS",
            "MODULE_UNICODE=Я中🙂", "MODULE_I64=549755813888",
            "MODULE_U64=18446744073709551615",
        ] + [f"MODULE_{module}_OK=true" for module in (
            "LIST", "BYTESIZE", "ANGLE", "VECTOR", "NUMBERS", "TEXT_MEMORY",
            "TIME", "MESSAGES",
        )]
        missing = [marker for marker in expected if marker not in text]
    fatal = any(marker in text for marker in (
        "SKADI_ESP32_SMOKE_FAIL", "SKADI_PI_FAIL", "Guru Meditation", "assert failed",
        "abort() was called", "Brownout detector",
        "SKADI_MODULES_FAIL",
    ))
    start_marker = {"pi": "SKADI_PI_START", "modules": "SKADI_MODULES_START",
                    "uart": "SKADI_ESP32_SMOKE_START"}[args.scenario]
    application_log = text.partition(start_marker)[2]
    fatal = fatal or any(marker in application_log for marker in (
        "rst:0x", "Task watchdog", "task_wdt:", "Stack canary watchpoint",
    ))
    if missing or fatal:
        print(f"Hardware smoke FAIL: missing={missing}, fatal_log={fatal}", file=sys.stderr)
        return 1
    print("Hardware smoke PASS", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
