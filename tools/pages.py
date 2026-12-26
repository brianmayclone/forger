#!/usr/bin/env python3
"""Put together what GitHub Pages offers: the large files of the version for
browsers.

    tools/pages.py OUT PACKED...

PACKED are the forger-web-files.tar.gz of the newest releases. A start page or
an installed app may still belong to an older version, so the files of several
versions lie next to each other. They are named after their content, what did
not change is there only once.
"""
import pathlib
import re
import sys
import tarfile

# GitHub allows 1 GB for all of it.
MOST = 900_000_000
NAME = re.compile(r"files/[0-9a-f]{20}\.[a-z0-9]+")


def main():
    out, packed = pathlib.Path(sys.argv[1]), sys.argv[2:]
    (out / "files").mkdir(parents=True)
    # Pages would leave out what it takes for sources of a blog.
    (out / ".nojekyll").touch()
    (out / "index.html").write_text(
        '<!doctype html><meta charset="utf-8"><title>Forger</title>\n'
        '<p>These are files of <a href="https://github.com/brianmayclone/forger">Forger</a>.\n'
    )
    total = 0
    for path in packed:
        with tarfile.open(path) as archive:
            for member in archive:
                if member.isdir():
                    continue
                if not member.isfile() or not NAME.fullmatch(member.name):
                    sys.exit(f"{path}: unexpected {member.name}")
                target = out / member.name
                if not target.exists():
                    target.write_bytes(archive.extractfile(member).read())
                    total += member.size
    if total > MOST:
        sys.exit(f"{total / 1e6:.0f} MB are too much for GitHub Pages")
    print(f"{len(packed)} versions, {total / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
