#!/usr/bin/env python3
"""Put the spoken lines into ./data/voices, after tools/data.py.

They are no part of the sources. FORGER_VOICES names a local folder, otherwise
voices.zip is loaded from the release named below. Only files with the
checksums of tools/voices.sha256 are taken. Without them the game shows the
words and stays silent.
"""
import hashlib
import io
import os
import pathlib
import shutil
import sys
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = ROOT / "data" / "voices"
SUMS = ROOT / "tools" / "voices.sha256"
URL = "https://github.com/brianmayclone/forger/releases/download/audio-1/voices.zip"


def local(folder):
    return lambda name: (pathlib.Path(folder) / name).read_bytes()


def network():
    with urllib.request.urlopen(URL, timeout=120) as answer:
        archive = zipfile.ZipFile(io.BytesIO(answer.read()))
    return archive.read


def main():
    wanted = [line.split("  ", 1) for line in SUMS.read_text().splitlines() if line]
    folder = os.environ.get("FORGER_VOICES")
    read = local(folder) if folder else network()
    shutil.rmtree(TARGET, ignore_errors=True)
    size = 0
    for sum, name in wanted:
        if ".." in name or name.startswith("/"):
            sys.exit(f"{name} is no name for a recording")
        data = read(name)
        if hashlib.sha256(data).hexdigest() != sum:
            shutil.rmtree(TARGET, ignore_errors=True)
            sys.exit(f"{name} is not the recording that was checked")
        path = TARGET / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        size += len(data)
    print(f"voices: {len(wanted)} files, {size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
