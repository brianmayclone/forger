#!/usr/bin/env python3
"""Stage Forger's own soundtrack for desktop game packages only."""
import hashlib
import io
import os
import shutil
import subprocess
import urllib.request
import zipfile

from fetch_voices import ROOT, RELEASES, install, local


def main():
    folder = os.environ.get("FORGER_MUSIC")
    if folder:
        install("music", local(folder))
        return
    if not os.environ.get("FORGER_MUSIC_KEY"):
        target = ROOT / "data/music"
        if target.exists():
            shutil.rmtree(target)
        print("No soundtrack supplied. Building without music.")
        return

    expected = (ROOT / "tools/music.bin.sha256").read_text().split()[0]
    with urllib.request.urlopen(f"{RELEASES}/audio-3/music.bin", timeout=120) as response:
        payload = response.read()
    if hashlib.sha256(payload).hexdigest() != expected:
        raise SystemExit("Incorrect checksum for music.bin")
    archive = subprocess.run(
        [os.environ.get("OPENSSL", "openssl"), "enc", "-d", "-aes-256-cbc",
         "-pbkdf2", "-iter", "200000", "-salt", "-pass", "env:FORGER_MUSIC_KEY"],
        input=payload, stdout=subprocess.PIPE, check=True,
    )
    with zipfile.ZipFile(io.BytesIO(archive.stdout)) as files:
        install("music", files.read)


if __name__ == "__main__":
    main()
