#!/usr/bin/env python3
"""Sign the files of a release, so that older games take them.

    tools/sign_update.py TAG < PRIVATE-KEY.pem

Reads SHA256SUMS.txt here and writes update.txt, which begins with the tag,
and update.sig. The server stays out: games up to 0.5.18 would take its archive
for their own every other time. Checks them against packaging/update-key.txt as the game does.
"""
import pathlib
import subprocess
import sys
import tempfile

PUBLIC = pathlib.Path(__file__).resolve().parent.parent / "packaging" / "update-key.txt"
# What comes before the 32 bytes of a public key in its file.
HEAD = bytes.fromhex("302a300506032b6570032100")


def main():
    listing = pathlib.Path("update.txt")
    files = pathlib.Path("SHA256SUMS.txt").read_text().splitlines()
    listing.write_text("\n".join([sys.argv[1], *(f for f in files if "forger-server-" not in f)]) + "\n")
    public = next(l for l in PUBLIC.read_text().splitlines() if l and not l.startswith("#"))
    with tempfile.TemporaryDirectory() as work:
        key, check = pathlib.Path(work, "key.pem"), pathlib.Path(work, "public.der")
        key.touch(0o600)
        key.write_text(sys.stdin.read())
        check.write_bytes(HEAD + bytes.fromhex(public))
        openssl = ["openssl", "pkeyutl", "-rawin", "-in", listing]
        subprocess.run([*openssl, "-sign", "-inkey", key, "-out", "update.sig"], check=True)
        subprocess.run([*openssl, "-verify", "-pubin", "-keyform", "DER", "-inkey", check, "-sigfile", "update.sig"], check=True)


if __name__ == "__main__":
    main()
