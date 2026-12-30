#!/usr/bin/env python3
"""Let a published game find the newest release by itself, then start that.

    tools/try_update.py PROGRAM OUTPUT-FOLDER [FILE...]

PROGRAM is an older version. It runs once for four minutes with its normal way
to look for updates, then a second time. Saves pictures of both, of the older
one every ten seconds, and writes down when files of the update come. FILE is
copied beside the newer game, for computers without a graphics card. Fails if
the second start is not the newer version.
"""
import os
import pathlib
import shutil
import subprocess
import sys
import threading
import time


def watch(home, began, over):
    """Tell what grows in the folder of the update."""
    last = {}
    while not over.wait(1):
        now = {}
        for p in home.rglob("*"):
            try:
                top = p.relative_to(home).parts[2:4]
                if p.is_file() and ".forger/program" in p.as_posix():
                    now["/".join(top)] = now.get("/".join(top), 0) + p.stat().st_size
            except OSError:
                pass  # Moved or deleted meanwhile.
        if now != last:
            print(f"{time.time() - began:6.1f} s", {k: f"{v / 1e6:.1f} MB" for k, v in now.items()}, flush=True)
        last = now


def start(program, out, name, second, every=0):
    script = out / f"{name}.txt"
    between = [f"{n}000 picture {name}-{n:03}.png\n" for n in range(every, second, every)] if every else []
    script.write_text("".join(between) + f"{second}000 picture {name}.png\n{second + 2}000 quit\n")
    env = dict(os.environ, FORGER_SCRIPT=str(script), HOME=str(out / "home"), USERPROFILE=str(out / "home"))
    began = time.time()
    over = threading.Event()
    threading.Thread(target=watch, args=(out / "home", began, over), daemon=True).start()
    with open(out / f"{name}.log", "wb") as log:
        code = subprocess.run([program], cwd=out, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=second + 120).returncode
    # On Windows the older game ends as soon as it has started the newer one.
    while not (out / f"{name}.png").exists() and time.time() - began < second + 120:
        time.sleep(1)
    time.sleep(5)
    over.set()
    print(f"== {name}: exit code {code}, picture {(out / f'{name}.png').exists()}")
    print((out / f"{name}.log").read_text("utf-8", "replace")[-5000:])


def main():
    program, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    (out / "home").mkdir(parents=True, exist_ok=True)
    start(program, out, "before", 240, 10)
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
