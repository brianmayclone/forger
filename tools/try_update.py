#!/usr/bin/env python3
"""Let a published game find the newest release by itself, then start that.

    tools/try_update.py PROGRAM OUTPUT-FOLDER [FILE...]

PROGRAM is an older version. It runs once for two minutes with its normal way
to look for updates, then a second time. Saves a picture of both. The files
are copied beside the newer game, for computers without a graphics card.
Fails if the second start is not the newer version.
"""
import os
import pathlib
import shutil
import subprocess
import sys
import time


def start(program, out, name, second):
    script = out / f"{name}.txt"
    script.write_text(f"{second}000 picture {name}.png\n{second + 2}000 quit\n")
    env = dict(os.environ, FORGER_SCRIPT=str(script), HOME=str(out / "home"), USERPROFILE=str(out / "home"))
    began = time.time()
    with open(out / f"{name}.log", "wb") as log:
        code = subprocess.run([program], cwd=out, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=second + 120).returncode
    # On Windows the older game ends as soon as it has started the newer one.
    while not (out / f"{name}.png").exists() and time.time() - began < second + 120:
        time.sleep(1)
    time.sleep(5)
    print(f"== {name}: exit code {code}, picture {(out / f'{name}.png').exists()}")
    print((out / f"{name}.log").read_text("utf-8", "replace")[-5000:])


def main():
    program, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    (out / "home").mkdir(parents=True, exist_ok=True)
    start(program, out, "before", 120)
    tags = {p: p.read_text().strip() for p in (out / "home").rglob("VERSION-TAG.txt")}
    print("waiting:", {str(p.relative_to(out)): t for p, t in tags.items()})
    for folder in [p.parent for p in tags]:
        for file in sys.argv[3:]:
            shutil.copy(file, folder)
    start(program, out, "after", 40)
    tags = {p.parent.name: p.read_text().strip() for p in (out / "home").rglob("VERSION-TAG.txt")}
    print("now:", tags)
    sys.exit("current" not in tags or not (out / "after.png").exists())


if __name__ == "__main__":
    main()
