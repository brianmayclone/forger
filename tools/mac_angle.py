"""Install a local ANGLE build into the app before the bundle is signed."""
import os
from pathlib import Path
import shutil
import subprocess

LIBRARIES = ("libGLESv2.dylib", "libEGL.dylib")


def source():
    value = os.environ.get("FORGER_ANGLE")
    if not value:
        return None
    root = Path(value).resolve(strict=True)
    for name in (*LIBRARIES, "LICENSE", "THIRD_PARTY_NOTICES"):
        path = root / name
        if not path.is_file() or not path.stat().st_size:
            raise ValueError(f"Missing ANGLE input {path}")
    return root


def install(target, inside):
    root = source()
    # Check the matching executable even if build and packaging run in
    # different processes and only one was given FORGER_ANGLE.
    binary = inside / "MacOS" / "forger"
    if (b"Metal scene: " in binary.read_bytes()) != bool(root):
        raise ValueError("Build and package must use the same FORGER_ANGLE setting")
    if not root:
        return
    arch = {"aarch64": "arm64", "x86_64": "x86_64"}[target.split("-")[0]]
    lib = inside / "Frameworks"
    lib.mkdir()
    for name in LIBRARIES:
        dest = lib / name
        shutil.copyfile(root / name, dest)
        subprocess.run(["lipo", dest, "-verify_arch", arch], check=True)
        deps = subprocess.check_output(["otool", "-L", dest], text=True)
        for line in deps.splitlines():
            if not line.startswith("\t"):
                continue
            path = line.strip().split(" (compatibility version")[0]
            other = Path(path).name
            if other == name or path.startswith(("/System/Library/", "/usr/lib/")):
                continue
            if other not in LIBRARIES:
                raise ValueError(f"Unbundled ANGLE dependency {path}")
            if path != f"@loader_path/{other}":
                subprocess.run(["install_name_tool", "-change", path, f"@loader_path/{other}", dest], check=True)
        subprocess.run(["codesign", "--force", "--sign", "-", dest], check=True)
    notices = inside / "Resources" / "ANGLE"
    notices.mkdir()
    for name in ("LICENSE", "THIRD_PARTY_NOTICES"):
        shutil.copyfile(root / name, notices / name)
