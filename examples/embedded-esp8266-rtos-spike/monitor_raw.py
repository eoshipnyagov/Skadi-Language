"""Finite Windows UART capture for the CH340 driver used in this experiment."""

import argparse
import ctypes
import sys
import time
from ctypes import wintypes

import serial


class ComStat(ctypes.Structure):
    _fields_ = [
        ("flags", wintypes.DWORD),
        ("cbInQue", wintypes.DWORD),
        ("cbOutQue", wintypes.DWORD),
    ]


def capture(port, seconds):
    # Some CH340 failures occur after the requested baud has already applied.
    for attempt in range(3):
        try:
            with serial.Serial(port, 74880, timeout=0.2):
                pass
            break
        except serial.SerialException:
            time.sleep(0.2)

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateFileW.argtypes = [
        wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p,
        wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE,
    ]
    kernel.CreateFileW.restype = wintypes.HANDLE
    kernel.EscapeCommFunction.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.EscapeCommFunction.restype = wintypes.BOOL
    kernel.ClearCommError.argtypes = [
        wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD), ctypes.POINTER(ComStat),
    ]
    kernel.ClearCommError.restype = wintypes.BOOL
    kernel.ReadFile.argtypes = [
        wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD,
        ctypes.POINTER(wintypes.DWORD), ctypes.c_void_p,
    ]
    kernel.ReadFile.restype = wintypes.BOOL
    kernel.PurgeComm.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.PurgeComm.restype = wintypes.BOOL
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    kernel.CloseHandle.restype = wintypes.BOOL

    handle = kernel.CreateFileW("\\\\.\\" + port, 0xC0000000, 0, None, 3, 0, None)
    if handle == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())

    chunks = []
    try:
        if not kernel.PurgeComm(handle, 0x8):  # discard earlier RX output
            raise ctypes.WinError(ctypes.get_last_error())
        # GPIO0 high, pulse EN low, then boot the flashed application.
        for function in (6, 3):  # CLR DTR, SET RTS
            if not kernel.EscapeCommFunction(handle, function):
                raise ctypes.WinError(ctypes.get_last_error())
        time.sleep(0.2)
        if not kernel.EscapeCommFunction(handle, 4):  # CLR RTS
            raise ctypes.WinError(ctypes.get_last_error())

        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            errors = wintypes.DWORD()
            state = ComStat()
            if not kernel.ClearCommError(handle, ctypes.byref(errors), ctypes.byref(state)):
                print(f"COM read stopped: Windows error {ctypes.get_last_error()}", file=sys.stderr)
                break
            if state.cbInQue:
                buffer = ctypes.create_string_buffer(min(state.cbInQue, 4096))
                received = wintypes.DWORD()
                if not kernel.ReadFile(handle, buffer, len(buffer), ctypes.byref(received), None):
                    raise ctypes.WinError(ctypes.get_last_error())
                chunks.append(buffer.raw[:received.value])
            time.sleep(0.05)
    finally:
        kernel.CloseHandle(handle)
    return b"".join(chunks).decode("utf-8", errors="replace")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="COM3")
    parser.add_argument("--seconds", type=float, default=8)
    args = parser.parse_args()
    if sys.platform != "win32":
        parser.error("This driver workaround uses Windows COM APIs.")
    if args.seconds <= 0:
        parser.error("--seconds must be positive")
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    output = capture(args.port, args.seconds)
    print(output)
    expected = "skadi task/channel total=3"
    if expected not in output:
        print(f"Expected UART result missing: {expected}", file=sys.stderr)
        return 1
    print("Hardware smoke PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
