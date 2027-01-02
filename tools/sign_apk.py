#!/usr/bin/env python3
"""Sign a package for Android (APK Signature Scheme v2), with openssl alone.

    tools/sign_apk.py IN.apk OUT.apk

The keys are in FORGER_ANDROID_KEYS or ~/.config/anyos-forger-android, see
tools/new_android_keys.sh. So they stay on the computer of the maker, which
needs no Android SDK. Scheme: source.android.com/docs/security/features/apksigning/v2
"""
import hashlib
import os
import pathlib
import struct
import subprocess
import sys
import tempfile

KEYS = pathlib.Path(os.environ.get("FORGER_ANDROID_KEYS") or pathlib.Path.home() / ".config" / "anyos-forger-android")
CHUNK = 1 << 20
RSA_SHA256 = 0x0103
BLOCK_V2 = 0x7109871A
MAGIC = b"APK Sig Block 42"


def long(data):
    return struct.pack("<I", len(data)) + data


def openssl(*args, data=None):
    return subprocess.run(["openssl", *map(str, args)], input=data, check=True, stdout=subprocess.PIPE).stdout


def parts(apk):
    """Content, list of files and the end. Nothing may follow the end."""
    end = apk.rfind(b"PK\x05\x06")
    if end < 0 or end + 22 + struct.unpack_from("<H", apk, end + 20)[0] != len(apk):
        raise SystemExit("this is no package")
    size, at = struct.unpack_from("<II", apk, end + 12)
    if at + size != end:
        raise SystemExit("the list of files is not where it should be")
    if apk[:at].endswith(MAGIC):
        raise SystemExit("the package is signed already")
    return apk[:at], apk[at:end], apk[end:]


def digest(sections):
    sums = []
    for section in sections:
        view = memoryview(section)
        for i in range(0, len(view), CHUNK):
            chunk = view[i:i + CHUNK]
            sums.append(hashlib.sha256(b"\xa5" + struct.pack("<I", len(chunk)) + chunk).digest())
    return hashlib.sha256(b"\x5a" + struct.pack("<I", len(sums)) + b"".join(sums)).digest()


def sign(apk, keys):
    content, listing, end = parts(apk)
    # The end names the place of the list. For the sum it is the place of the
    # block with the signature, which is where the list is now.
    certificate = openssl("x509", "-in", keys / "app.crt", "-outform", "DER")
    public = openssl("pkey", "-in", keys / "app.key", "-pubout", "-outform", "DER")
    sums = long(struct.pack("<I", RSA_SHA256) + long(digest([content, listing, end])))
    signed = long(sums) + long(long(certificate)) + long(b"")
    with tempfile.NamedTemporaryFile() as file:
        file.write(signed)
        file.flush()
        signature = openssl("dgst", "-sha256", "-sign", keys / "app.key", file.name)
    signer = long(signed) + long(long(struct.pack("<I", RSA_SHA256) + long(signature))) + long(public)
    value = long(long(signer))
    pair = struct.pack("<QI", len(value) + 4, BLOCK_V2) + value
    size = struct.pack("<Q", len(pair) + 24)
    block = size + pair + size + MAGIC
    end = end[:16] + struct.pack("<I", len(content) + len(block)) + end[20:]
    return b"".join([content, block, listing, end])


def main():
    old, new = map(pathlib.Path, sys.argv[1:])
    new.write_bytes(sign(old.read_bytes(), KEYS))


if __name__ == "__main__":
    main()
