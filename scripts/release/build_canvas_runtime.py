"""Build the SDL3 static library and headers shipped with Linux Skadi."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import urllib.request


SDL_VERSION = "3.2.28"
SDL_SHA256 = "1330671214d146f8aeb1ed399fc3e081873cdb38b5189d1f8bb6ab15bbc04211"


def build(work: Path, output: Path) -> None:
    if platform.system() != "Linux":
        raise ValueError("Canvas release runtime must be built natively on Linux")
    work.mkdir(parents=True, exist_ok=True)
    archive = work / f"SDL3-{SDL_VERSION}.tar.gz"
    if not archive.is_file():
        urllib.request.urlretrieve(f"https://libsdl.org/release/{archive.name}", archive)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != SDL_SHA256:
        raise ValueError("SDL3 source checksum mismatch")
    source = work / f"SDL3-{SDL_VERSION}"
    if not source.is_dir():
        with tarfile.open(archive) as tar:
            for member in tar.getmembers():
                path = Path(member.name)
                if path.is_absolute() or ".." in path.parts or member.issym() or member.islnk():
                    raise ValueError(f"unexpected SDL3 archive entry: {member.name}")
            tar.extractall(work)
    build_dir = work / "build"
    prefix = (work / "install").resolve()
    subprocess.run([
        "cmake", "-S", str(source), "-B", str(build_dir),
        "-DCMAKE_BUILD_TYPE=Release", f"-DCMAKE_INSTALL_PREFIX={prefix}",
        "-DCMAKE_INSTALL_LIBDIR=lib", "-DSDL_SHARED=OFF", "-DSDL_STATIC=ON",
        "-DSDL_TESTS=OFF", "-DSDL_TEST_LIBRARY=OFF", "-DSDL_EXAMPLES=OFF",
        "-DSDL_AUDIO=OFF", "-DSDL_CAMERA=OFF", "-DSDL_JOYSTICK=OFF",
        "-DSDL_HAPTIC=OFF", "-DSDL_SENSOR=OFF",
        "-DSDL_X11=ON", "-DSDL_WAYLAND=ON",
    ], check=True)
    config = (build_dir / "include-config-release/build_config/SDL_build_config.h").read_text()
    for required in ("SDL_VIDEO_DRIVER_X11", "SDL_VIDEO_DRIVER_WAYLAND"):
        if f"#define {required} 1" not in config:
            raise ValueError(f"required SDL3 backend was not built: {required}")
    subprocess.run(["cmake", "--build", str(build_dir), "--parallel", "4"], check=True)
    subprocess.run(["cmake", "--install", str(build_dir)], check=True)
    output.mkdir(parents=True, exist_ok=True)
    shutil.copytree(prefix / "include/SDL3", output / "include/SDL3", dirs_exist_ok=True)
    (output / "lib").mkdir(exist_ok=True)
    shutil.copyfile(prefix / "lib/libSDL3.a", output / "lib/libSDL3.a")
    shutil.copyfile(source / "LICENSE.txt", output / "LICENSE-SDL.txt")
    # SDL vendors permissively licensed code and Wayland protocol descriptions.
    # Preserve their leading copyright/license blocks alongside the binary SDK.
    notices = []
    for path in sorted(source.rglob("*")):
        if not path.is_file() or path.suffix not in (".c", ".h", ".xml"):
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        blocks = re.findall(r"/\*.*?\*/|<!--.*?-->|<copyright>.*?</copyright>", text, re.S)
        for block in blocks:
            if "copyright" in block.lower() and (
                "permission" in block.lower() or "redistribution" in block.lower()
                or "public domain" in block.lower()
            ):
                notices.append(f"{path.relative_to(source).as_posix()}\n{block}")
    for path in sorted(source.rglob("LICENSE*")):
        if path.is_file():
            notices.append(f"{path.relative_to(source).as_posix()}\n{path.read_text(encoding='utf-8')}")
    (output / "THIRD-PARTY-NOTICES.txt").write_text("\n\n".join(notices) + "\n", encoding="utf-8")
    (output / "VERSION").write_text(f"{SDL_VERSION}\n", encoding="ascii")
    (output / "ARCH").write_text(f"{platform.machine()}\n", encoding="ascii")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    build(args.work_dir, args.output_dir)
