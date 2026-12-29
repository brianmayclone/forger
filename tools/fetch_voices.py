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
import tempfile
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RELEASES = "https://github.com/brianmayclone/forger/releases/download"


def local(folder):
    return lambda name: (pathlib.Path(folder) / name).read_bytes()


def network(url):
    with urllib.request.urlopen(url, timeout=120) as answer:
        archive = zipfile.ZipFile(io.BytesIO(answer.read()))
    return archive.read


def install(kind, read):
    target = ROOT / "data" / kind
    sums = ROOT / "tools" / f"{kind}.sha256"
    wanted = [line.split("  ", 1) for line in sums.read_text().splitlines() if line]
    if not wanted:
        sys.exit(f"Empty manifest for {kind}")
    size = 0
    with tempfile.TemporaryDirectory(dir=ROOT) as temp:
        for digest, name in wanted:
            if ".." in name or "\\" in name or ":" in name or name.startswith("/"):
                sys.exit(f"{name} is no name for a recording")
            data = read(name)
            if hashlib.sha256(data).hexdigest() != digest:
                sys.exit(f"{name} is not the recording that was checked")
            path = pathlib.Path(temp) / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            size += len(data)
        target.parent.mkdir(exist_ok=True)
        if target.exists():
            shutil.rmtree(target)
        shutil.move(temp, target)
    print(f"{kind}: {len(wanted)} files, {size / 1e6:.1f} MB")


if __name__ == "__main__":
    folder = os.environ.get("FORGER_VOICES")
    install("voices", local(folder) if folder else network(f"{RELEASES}/audio-1/voices.zip"))
