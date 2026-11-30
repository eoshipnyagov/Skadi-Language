"""Flash an ESP-IDF firmware package through a BeagleBone UART."""

import argparse
import json
import pathlib
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=pathlib.Path)
    parser.add_argument("--port", default="/dev/ttyS1")
    parser.add_argument("--baud", type=int, default=460800)
    parser.add_argument("--esptool", type=pathlib.Path, help="Standalone esptool.py; otherwise use the installed module")
    args = parser.parse_args()
    manifest = json.loads((args.package / "flasher_args.json").read_text())
    if manifest["extra_esptool_args"]["chip"] != "esp32":
        parser.error("This hardware transport was tested only with ESP32.")
    tool = [sys.executable, str(args.esptool)] if args.esptool else [sys.executable, "-m", "esptool"]
    command = tool + [
        "--chip", "esp32", "--port", args.port, "--baud", str(args.baud),
        "--before", "no_reset", "--after", "no_reset", "--connect-attempts", "2",
        "write_flash",
    ] + manifest["write_flash_args"]
    for offset, name in sorted(manifest["flash_files"].items(), key=lambda item: int(item[0], 0)):
        image = args.package / pathlib.PurePosixPath(name).name
        if not image.is_file():
            parser.error(f"Missing firmware image: {image}")
        command += [offset, str(image)]
    return subprocess.call(command)


if __name__ == "__main__":
    raise SystemExit(main())
