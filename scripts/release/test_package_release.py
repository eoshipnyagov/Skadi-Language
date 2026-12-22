from __future__ import annotations

import os
from pathlib import Path
import sys
import struct
import tarfile
import tempfile
import unittest
import zipfile


sys.path.insert(0, str(Path(__file__).resolve().parent))
from package_release import (
    normalize_version,
    package,
    sha256,
    workspace_version,
    write_checksums,
    validate_static_musl,
)


def elf_fixture(machine: int = 62, segment_type: int = 1, dynamic_tag: int = 0) -> bytes:
    # Structural ELF fixture for archive/guard tests, not an executable smoke substitute.
    ident = b"\x7fELF\x02\x01\x01" + b"\0" * 9
    header = struct.pack("<16sHHIQQQIHHHHHH", ident, 3, machine, 1, 0, 64, 0, 0, 64, 56, 1, 0, 0, 0)
    segment = struct.pack("<IIQQQQQQ", segment_type, 0, 120, 0, 0, 16, 16, 8)
    return header + segment + struct.pack("<qQ", dynamic_tag, 0)


class PackageReleaseTests(unittest.TestCase):
    def canvas_runtime(self, root: Path) -> Path:
        runtime = root / "runtime"
        files = {
            "include/SDL3/SDL.h": b"/* SDL */",
            "lib/libSDL3.a": b"!<arch>\n",
            "LICENSE-SDL.txt": b"SDL license",
            "THIRD-PARTY-NOTICES.txt": b"Third-party licenses",
            "VERSION": b"3.2.28\n",
            "ARCH": b"x86_64\n",
        }
        for name, contents in files.items():
            path = runtime / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(contents)
        return runtime

    def test_windows_and_posix_archives_are_deterministic_and_complete(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            binary = root / "skadi"
            binary.write_bytes(elf_fixture())
            version = workspace_version()
            runtime = self.canvas_runtime(root)

            first = root / "first"
            second = root / "second"
            windows_one = package(binary, "x86_64-pc-windows-msvc", version, first)
            windows_two = package(binary, "x86_64-pc-windows-msvc", version, second)
            linux_one = package(binary, "x86_64-unknown-linux-musl", version, first, runtime)
            linux_two = package(binary, "x86_64-unknown-linux-musl", version, second, runtime)

            self.assertEqual(sha256(windows_one), sha256(windows_two))
            self.assertEqual(sha256(linux_one), sha256(linux_two))

            expected_root = f"skadi-v{version}-x86_64-pc-windows-msvc"
            with zipfile.ZipFile(windows_one) as archive:
                names = set(archive.namelist())
                self.assertIn(f"{expected_root}/skadi.exe", names)
                self.assertEqual(archive.read(f"{expected_root}/skadi-cli.exe"), archive.read(f"{expected_root}/skadi.exe"))
                self.assertIn(f"{expected_root}/VERSION", names)
                self.assertIn(f"{expected_root}/LICENSE", names)
                self.assertIn(f"{expected_root}/README.md", names)
                self.assertIn(f"{expected_root}/CHANGELOG.md", names)
                self.assertIn(f"{expected_root}/INSTALL.txt", names)

            expected_root = f"skadi-v{version}-x86_64-unknown-linux-musl"
            with tarfile.open(linux_one, "r:gz") as archive:
                names = set(archive.getnames())
                self.assertIn(f"{expected_root}/skadi", names)
                self.assertIn(f"{expected_root}/skadi-cli", names)
                mode = archive.getmember(f"{expected_root}/skadi").mode
                self.assertEqual(mode, 0o755)
                self.assertIn(f"{expected_root}/skadi-runtime/{version}/sdl3/lib/libSDL3.a", names)

    def test_linux_release_requires_complete_runtime_for_its_architecture(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            binary = root / "skadi"
            binary.write_bytes(elf_fixture())
            args = (binary, "x86_64-unknown-linux-musl", workspace_version(), root / "dist")
            with self.assertRaisesRegex(ValueError, "require --canvas-runtime"):
                package(*args)
            runtime = self.canvas_runtime(root)
            (runtime / "ARCH").write_text("aarch64\n")
            with self.assertRaisesRegex(ValueError, "architecture"):
                package(*args, runtime)
            (runtime / "lib/libSDL3.a").unlink()
            with self.assertRaisesRegex(ValueError, "missing"):
                package(*args, runtime)

    def test_checksum_manifest_is_sorted_and_verifiable(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "b.zip").write_bytes(b"b")
            (root / "a.tar.gz").write_bytes(b"a")
            (root / "SkadiSetup-1.3.0-x64.exe").write_bytes(b"setup")
            output = write_checksums(root, root / "SHA256SUMS")
            lines = output.read_text(encoding="ascii").splitlines()
            self.assertTrue(lines[0].endswith("  a.tar.gz"))
            self.assertTrue(lines[1].endswith("  b.zip"))
            self.assertTrue(lines[2].endswith("  SkadiSetup-1.3.0-x64.exe"))

    def test_package_rejects_version_drift(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            binary = root / "skadi"
            binary.write_bytes(b"binary")
            with self.assertRaisesRegex(ValueError, "does not match"):
                package(binary, "x86_64-unknown-linux-musl", "9.9.9", root / "dist")

    def test_version_normalization_accepts_tag_prefix(self) -> None:
        version = workspace_version()
        self.assertEqual(normalize_version(f"v{version}"), version)

    def test_musl_accepts_static_pie_and_rejects_runtime_loader_dependencies(self) -> None:
        target = "x86_64-unknown-linux-musl"
        validate_static_musl(elf_fixture(), target)
        validate_static_musl(elf_fixture(segment_type=2), target)
        validate_static_musl(elf_fixture(machine=183), "aarch64-unknown-linux-musl")
        for payload, message in [(elf_fixture(segment_type=3), "dynamic interpreter"),
                                 (elf_fixture(segment_type=2, dynamic_tag=1), "shared library"),
                                 (elf_fixture(machine=183), "architecture"),
                                 (elf_fixture()[:100], "truncated"),
                                 (b"not an ELF", "ELF64")]:
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                validate_static_musl(payload, target)

    def test_musl_packaging_rejects_dynamic_binary_before_writing_an_archive(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            binary = root / "skadi"
            binary.write_bytes(elf_fixture(segment_type=3))
            with self.assertRaisesRegex(ValueError, "dynamic interpreter"):
                package(binary, "x86_64-unknown-linux-musl", workspace_version(), root / "dist")
            self.assertEqual(list((root / "dist").iterdir()), [])


if __name__ == "__main__":
    os.environ.setdefault("SOURCE_DATE_EPOCH", "0")
    unittest.main()
