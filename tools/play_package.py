#!/usr/bin/env python3
"""Start a packed game and save a picture of the title and of the world.

    tools/play_package.py PROGRAM OUTPUT-FOLDER [title] [world] [water]

Fails if the game does not start, does not end by itself or shows only one
colour. For the title, require a second, different frame after entering the
event loop. Read the final Metal drawable on macOS, or OpenGL before swap.
The scene "water" opens the saved world of tests/water and wants the blue of
its pond in the middle of the picture.
Set FORGER_REQUIRE_METAL=1 to reject fallback rendering on a Mac with a GPU.
Whether the picture is right, a person has to see.
"""
import os
import pathlib
import shutil
import subprocess
import sys
import zlib

# A dry pond has nothing blue.
WATER = 0.05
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


def blue(png):
    """Part of the points that are water: clearly more blue than red, below the sky."""
    data = png.read_bytes()
    width, height = (int.from_bytes(data[i:i + 4], "big") for i in (16, 20))
    at, packed = 8, b""
    while at < len(data):
        size = int.from_bytes(data[at:at + 4], "big")
        if data[at + 4:at + 8] == b"IDAT":
            packed += data[at + 8:at + 8 + size]
        at += size + 12
    rows, line = zlib.decompress(packed), width * 3 + 1
    lower = b"".join(rows[y * line + 1:(y + 1) * line] for y in range(height // 2, height * 4 // 5))
    return sum(lower[i + 2] > lower[i] + 25 for i in range(0, len(lower), 3)) * 3 / len(lower)


def main():
    program, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    (out / "home").mkdir(parents=True, exist_ok=True)
    good = True
    for scene in sys.argv[3:] or ["title", "world"]:
        if scene not in ("title", "world", "water"):
            sys.exit(f"Unknown scene {scene}")
        args = {"world": ["--showcase"], "water": ["--open=pond", "--hour=11"]}.get(scene, [])
        if scene == "water":
            shutil.copytree(ROOT / "tests" / "water" / "worlds", out / "home" / ".forger" / "worlds", dirs_exist_ok=True)
        picture = out / f"{scene}.png"
        picture.unlink(missing_ok=True)
        if scene == "title":
            args.append("--fps-log")
            second = out / "title-next.png"
            second.unlink(missing_ok=True)
        env = dict(os.environ, FORGER_SCRIPT=str(ROOT / "tests" / f"{scene}.txt"), HOME=str(out / "home"))
        with open(out / f"{scene}.log", "wb") as log:
            try:
                code = subprocess.run([program, *args], cwd=out, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=150).returncode
            except subprocess.TimeoutExpired:
                code = "none, it did not end"
        log = (out / f"{scene}.log").read_text("utf-8", "replace")
        print(log[-6000:])
        if env.get("FORGER_REQUIRE_METAL") in ("1", "scene"):
            metal = "Metal presentation: " in log and "Metal could not present" not in log
            if env.get("FORGER_REQUIRE_METAL") == "scene":
                metal &= "Metal scene: " in log
            print(f"{scene}: Metal presentation active without errors: {metal}")
            good &= metal
        if scene == "title":
            # The game's PNG writer is deterministic and stores only pixels.
            entered = log.find("forger: entering event loop")
            first = log.find("saved title.png")
            last = log.find("saved title-next.png")
            changed = (0 <= entered < first < last and picture.is_file() and second.is_file()
                       and colours(second) > 1000 and picture.read_bytes() != second.read_bytes())
            print(f"title changed after entering the event loop: {changed}")
            good &= changed
        count = colours(picture) if picture.exists() else 0
        print(f"{scene}: exit code {code}, {count} colours")
        if scene == "water":
            part = blue(picture) if picture.exists() else 0
            print(f"water covers {part:.0%} of the lower picture")
            good &= part > WATER
        good &= code == 0 and count > 1000
    sys.exit(not good)


if __name__ == "__main__":
    main()
