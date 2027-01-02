#!/usr/bin/env python3
"""Sign the files of a release, so that older games take them.

    tools/sign_update.py TAG < PRIVATE-KEY.pem
    tools/sign_update.py --android TAG

The second way is for the package of Android, see docs/android.md. It takes its
own key from FORGER_ANDROID_KEYS and writes update-android.txt and .sig.

Reads SHA256SUMS.txt here and writes update.txt, which begins with the tag,
and update.sig. The server stays out: games up to 0.5.18 would take its archive
for their own every other time. Checks them against packaging/update-key.txt as the game does.
"""
import os
import pathlib
import subprocess
import sys
import tempfile

PUBLIC = pathlib.Path(__file__).resolve().parent.parent / "packaging" / "update-key.txt"
# What comes before the 32 bytes of a public key in its file.
HEAD = bytes.fromhex("302a300506032b6570032100")


def main():
    android = sys.argv[1] == "--android"
    listing = pathlib.Path("update-android.txt" if android else "update.txt")
    files = pathlib.Path("SHA256SUMS.txt").read_text().splitlines()
    listing.write_text("\n".join([sys.argv[-1], *(f for f in files if "forger-server-" not in f)]) + "\n")
    if android:
        keys = pathlib.Path(os.environ.get("FORGER_ANDROID_KEYS") or pathlib.Path.home() / ".config" / "anyos-forger-android")
        private, file = (keys / "update.key").read_text(), PUBLIC.parent / "android" / PUBLIC.name
    else:
        private, file = sys.stdin.read(), PUBLIC
    public = os.environ.get("FORGER_UPDATE_KEY") if android else None
    public = public or next(l for l in file.read_text().splitlines() if l and not l.startswith("#"))
    signature = listing.with_suffix(".sig")
    with tempfile.TemporaryDirectory() as work:
        key, check = pathlib.Path(work, "key.pem"), pathlib.Path(work, "public.der")
        key.touch(0o600)
        key.write_text(private)
        check.write_bytes(HEAD + bytes.fromhex(public))
        openssl = ["openssl", "pkeyutl", "-rawin", "-in", listing]
        subprocess.run([*openssl, "-sign", "-inkey", key, "-out", signature], check=True)
        subprocess.run([*openssl, "-verify", "-pubin", "-keyform", "DER", "-inkey", check, "-sigfile", signature], check=True)


if __name__ == "__main__":
    main()
