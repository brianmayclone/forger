#!/usr/bin/env python3
"""Start a packed game and save a picture of the title and of the world.

    tools/play_package.py PROGRAM OUTPUT-FOLDER [title] [world]

Fails if the game does not start, does not end by itself or shows only one
colour. Whether the picture is right, a person has to see.
"""
import os
import pathlib
import subprocess
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent


def colours(png):
    """Different colours in a picture of this program: no filters, 8 bit RGB."""
    data = png.read_bytes()
    width = int.from_bytes(data[16:20], "big")
    at, packed = 8, b""
    while at < len(data):
        size = int.from_bytes(data[at:at + 4], "big")
        if data[at + 4:at + 8] == b"IDAT":
            packed += data[at + 8:at + 8 + size]
        at += size + 12
    rows, seen = zlib.decompress(packed), set()
    for start in range(0, len(rows), width * 3 + 1):
        row = rows[start + 1:start + 1 + width * 3]
        seen.update(row[i:i + 3] for i in range(0, len(row), 3))
    return len(seen)


def main():
    program, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    (out / "home").mkdir(parents=True, exist_ok=True)
    good = True
    for scene in sys.argv[3:] or ["title", "world"]:
        args = ["--showcase"] if scene == "world" else []
        env = dict(os.environ, FORGER_SCRIPT=str(ROOT / "tests" / f"{scene}.txt"), HOME=str(out / "home"))
        with open(out / f"{scene}.log", "wb") as log:
            try:
                code = subprocess.run([program, *args], cwd=out, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=150).returncode
            except subprocess.TimeoutExpired:
                code = "none, it did not end"
        print((out / f"{scene}.log").read_text("utf-8", "replace")[-6000:])
        picture = out / f"{scene}.png"
        count = colours(picture) if picture.exists() else 0
        print(f"{scene}: exit code {code}, {count} colours")
        good &= code == 0 and count > 1000
    sys.exit(not good)


if __name__ == "__main__":
    main()
