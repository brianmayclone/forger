#!/usr/bin/env python3
"""Get the parts of the NVIDIA DLSS SDK that a version with DLSS needs.

    export FORGER_NGX=$(tools/fetch_dlss.py FOLDER)

The kit has a license of its own, which whoever builds with it agrees to. It
never gets into this repository. Read its section 7 before giving a version
with DLSS to others: NVIDIA wants to approve how its names are shown first.
"""
import hashlib
import pathlib
import sys
import urllib.request

VERSION = "v310.9.16"
SOURCE = f"https://raw.githubusercontent.com/NVIDIA/DLSS/{VERSION}/"
SUMS = pathlib.Path(__file__).with_name("dlss-kit.sha256")


def main():
    folder = pathlib.Path(sys.argv[1]).resolve()
    for line in SUMS.read_text().splitlines():
        wanted, name = line.split("  ")
        file = folder / name
        good = lambda data: hashlib.sha256(data).hexdigest() == wanted
        if file.exists() and good(file.read_bytes()):
            continue
        with urllib.request.urlopen(SOURCE + name) as answer:
            data = answer.read()
        if not good(data):
            raise SystemExit(f"{name} is not the file it should be")
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(data)
    print(folder)


if __name__ == "__main__":
    main()
