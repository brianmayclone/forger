#!/usr/bin/env python3
"""Put the files the game loads into ./data: textures, fonts, translations.

The textures are painted here by the tool of anyOS, never by the game.
"""
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ANYOS = ROOT / "anyos"


def main():
    data = ROOT / "data"
    work = ROOT / "target" / "tools"
    work.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(data, ignore_errors=True)
    painter = work / ("forger-textures.exe" if sys.platform == "win32" else "forger-textures")
    core = work / "liblibforger.rlib"
    rustc = ["rustc", "--edition", "2021", "-O", "-Awarnings"]
    source = ANYOS / "libs" / "libforger" / "src" / "lib.rs"
    subprocess.run([*rustc, "--crate-type", "rlib", "--crate-name", "libforger", "-o", core, source], cwd=ROOT, check=True)
    source = ANYOS / "tools" / "forger-textures" / "main.rs"
    subprocess.run([*rustc, "--extern", f"libforger={core}", "-o", painter, source], cwd=ROOT, check=True)
    subprocess.run([painter, data / "textures"], check=True)
    system = ANYOS / "sysroot" / "System"
    (data / "fonts").mkdir()
    for name in ["inter-regular.ttf", "inter-bold.ttf", "LICENSE-Inter.txt", "eb-garamond.ttf", "LICENSE-EBGaramond.txt"]:
        shutil.copy2(system / "fonts" / name, data / "fonts")
    shutil.copytree(system / "translations", data / "translations")
    size = sum(f.stat().st_size for f in data.rglob("*") if f.is_file())
    print(f"data: {size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
