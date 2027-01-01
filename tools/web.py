#!/usr/bin/env python3
"""Put the version for browsers together in dist/web, or show it.

    tools/web.py           build the program and pack everything
    tools/web.py --serve   and offer it on http://127.0.0.1:8765
    tools/web.py --files https://example.org/forger/ --pack
                           the large files are offered at another address, and
                           both parts are packed for a release

FORGER_TAG is the name of the release, such as v0.5.13. With --files and
--serve the large files are offered there, too, if that is on this computer.

Needs `rustup target add wasm32-wasip1-threads` and ./data, see tools/data.py.
A server should send the two headers in HEADERS for all files of the page, else
the service worker adds them after loading twice. The server of the large files
only has to allow other pages to read them (access-control-allow-origin).
"""
import argparse
import gzip
import hashlib
import http.server
import json
import os
import pathlib
import shutil
import subprocess
import tarfile
import threading
import urllib.parse
import zipfile
from concurrent.futures import ThreadPoolExecutor

import web_numbers
from package import ICONS, VERSION, papers

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "wasm32-wasip1-threads"
OUT = ROOT / "dist" / "web"
# Large files, if they have an address of their own.
LARGE = ROOT / "dist" / "web-files"
# Without them browsers give no memory to threads.
HEADERS = {"Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp"}
# Bytes before the pictures in a file of materials.
HEAD = 16
# The game starts without these and shows them once they are there.
LATER = {"textures/colors.tex", "textures/slopes.tex", "textures/stuff.tex"}


def pack(job):
    path, source, out = job
    content = source.read_bytes()
    private(content)
    about = {"path": path, "size": len(content), "parts": [store(content[a:b], out) | {"from": a, "size": b - a} | more for a, b, more in cut(path, len(content))]}
    return about | ({"later": True} if path.removeprefix("data/") in LATER else {})


def cut(path, size):
    """Phones leave out the finest level of the materials, three quarters."""
    if path.removeprefix("data/") not in LATER:
        return [(0, size, {})]
    # Ten levels from 512 points to one, in blocks of 4 by 4 with 16 bytes.
    layers, rest = divmod(size - HEAD, sum(max(1, (512 >> i) // 4) ** 2 * 16 for i in range(10)))
    if rest:
        raise SystemExit(f"{path} is not as expected, see textures/store.rs")
    fine = HEAD + layers * 128 * 128 * 16
    return [(0, HEAD, {}), (HEAD, fine, {"fine": True}), (fine, size, {})]


def store(content, out):
    # The same content has the same name, so browsers may keep it.
    name = f"files/{hashlib.sha256(content).hexdigest()[:20]}.gz"
    kept = ROOT / "target" / "web" / name
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        # Two equal parts may be stored at the same time.
        new = kept.with_suffix(f".{threading.get_ident()}")
        new.write_bytes(gzip.compress(content, 9, mtime=0))
        new.replace(kept)
    shutil.copyfile(kept, out / name)
    return {"name": name, "packed": kept.stat().st_size}


def compiler():
    """The program shall not name folders of the computer it is built on."""
    cargo = os.environ.get("CARGO_HOME", pathlib.Path.home() / ".cargo")
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()
    # The last one that fits counts.
    names = [(pathlib.Path.home(), "home"), (ROOT, "forger"), (cargo, "cargo"), (sysroot, "rust")]
    # Cargo adds these to the ones in .cargo/config.toml.
    flags = [f"--remap-path-prefix={folder}=/{name}" for folder, name in names]
    return {**os.environ, f"CARGO_TARGET_{TARGET.upper().replace('-', '_')}_RUSTFLAGS": " ".join(flags)}


def private(content):
    """Fails if something to publish names the folder of who built it."""
    if os.fsencode(pathlib.Path.home()) in content:
        raise SystemExit("a file names the home folder of this computer, nothing is packed")


def sounds(address, out):
    """Speech by language and chapter, and each piece of music. The page brings
    them when the game asks, see web/sounds.js. Without recordings none."""
    data = ROOT / "data"
    parts = {}
    for line in (ROOT / "tools" / "voices.chapters").read_text().splitlines():
        chapter, name = line.split(" ")
        file = data / "voices" / f"{name}.ogg"
        if file.exists():
            parts.setdefault(f"data/voices/{name.split('/')[0]}/{chapter}", []).append(file)
    known = {file for files in parts.values() for file in files}
    lost = [file.name for file in (data / "voices").glob("*/*.ogg") if file not in known]
    if lost:
        raise SystemExit(f"{len(lost)} recordings have no chapter in tools/voices.chapters: {lost[:3]}")
    for file in sorted((data / "music").glob("*.ogg")):
        parts[f"data/music/{file.stem}"] = [file]

    def one(part):
        name, files = part
        contents = [file.read_bytes() for file in files]
        about = [[f"data/{file.relative_to(data).as_posix()}", len(content)] for file, content in zip(files, contents)]
        return {"id": name, "files": about} | store(b"".join(contents), out)
    with ThreadPoolExecutor(4) as many:
        return {"base": address or "./", "parts": list(many.map(one, parts.items()))}


def build(address, program, speaker):
    web_numbers.check()
    if program:
        subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET, "-p", "forger",
                        "--no-default-features", "--features", "native"], cwd=ROOT, check=True, env=compiler())
    for old in (OUT, LARGE):
        shutil.rmtree(old, ignore_errors=True)
    shutil.copytree(ROOT / "web", OUT)
    large = LARGE if address else OUT
    (large / "files").mkdir(parents=True)
    shutil.copy2(ROOT / "docs" / "images" / "icon.png", OUT / "icon.png")
    shutil.copy2(ICONS / "linux-512.png", OUT / "icon-512.png")
    shutil.copy2(ICONS / "macos-ios-1024.png", OUT / "icon-full.png")
    data = ROOT / "data"
    jobs = [("forger.wasm", ROOT / "target" / TARGET / "release" / "forger.wasm", large)]
    # Speech and music come later, see sounds().
    for file in sorted(data.rglob("*")):
        if file.is_file() and file.relative_to(data).parts[0] not in ("voices", "music"):
            jobs.append((f"data/{file.relative_to(data).as_posix()}", file, large))
    with ThreadPoolExecutor(4) as many:
        files = list(many.map(pack, jobs))
    heard = sounds(speaker or address, large)
    for kind in ("voices", "music"):
        if (data / kind / "LICENSE.txt").exists():
            shutil.copy2(data / kind / "LICENSE.txt", OUT / f"LICENSE-{kind}.txt")
    # What the service worker keeps for a start without a connection.
    page = ["./", "files.json"] + sorted(f.name for f in OUT.iterdir() if f.is_file() and f.name not in ("index.html", "service.js"))
    (OUT / "files.json").write_text(json.dumps({"version": VERSION, "base": address or "./", "page": page, "files": files, "sounds": heard}))
    papers(OUT)
    for file in OUT.iterdir():
        if file.is_file():
            private(file.read_bytes())
    def packed(which):
        return sum(p["packed"] for f in files for p in f["parts"] if which(f, p)) / 1e6
    first, both = packed(lambda f, p: "later" not in f), packed(lambda f, p: True)
    print(f"dist/web: {first:.1f} MB until the start, {both:.1f} MB in all, {packed(lambda f, p: 'fine' not in p):.1f} MB on phones")
    for kind in ("voices/en", "voices/de", "voices/fr", "voices/it", "music"):
        print(f"{kind}: {sum(p['packed'] for p in heard['parts'] if p['id'].startswith(f'data/{kind}/')) / 1e6:.1f} MB when it is needed")


def anonymous(member):
    member.uid = member.gid = 0
    member.uname = member.gname = ""
    return member


def pack_all():
    with zipfile.ZipFile(ROOT / "dist" / "forger-play.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as out:
        for f in sorted(OUT.rglob("*")):
            if f.is_file():
                out.write(f, f.relative_to(OUT).as_posix())
    if not LARGE.exists():
        return
    with tarfile.open(ROOT / "dist" / "forger-web-files.tar.gz", "w:gz", compresslevel=1) as out:
        for f in sorted((LARGE / "files").iterdir()):
            out.add(f, f"files/{f.name}", filter=anonymous)


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript", ".gz": "application/octet-stream"}

    folder, headers_sent = OUT, HEADERS

    def __init__(self, *args):
        super().__init__(*args, directory=self.folder)

    def end_headers(self):
        for name, value in self.headers_sent.items():
            self.send_header(name, value)
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def log_message(self, *_):
        pass


class LargeHandler(Handler):
    """Like GitHub Pages."""
    folder, headers_sent = LARGE, {"Access-Control-Allow-Origin": "*"}


class PlainHandler(Handler):
    """A server that knows nothing about threads."""
    headers_sent = {}


def main():
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--serve", action="store_true")
    options.add_argument("--no-build", action="store_true")
    options.add_argument("--port", type=int, default=8765)
    options.add_argument("--files", metavar="ADDRESS", help="where the large files will be")
    options.add_argument("--sounds", metavar="ADDRESS", help="where speech and music will be, if not with the large files")
    options.add_argument("--pack", action="store_true", help="also write dist/forger-play.zip, and dist/forger-web-files.tar.gz with --files")
    options.add_argument("--plain", action="store_true", help="serve without the headers for threads")
    options = options.parse_args()
    if options.files and not options.files.endswith("/"):
        options.files += "/"
    if options.sounds and not options.sounds.endswith("/"):
        options.sounds += "/"
    build(options.files, not options.no_build, options.sounds)
    if options.pack:
        pack_all()
    if options.serve:
        print(f"http://127.0.0.1:{options.port}", flush=True)
        other = urllib.parse.urlsplit(options.files or "")
        if other.hostname == "127.0.0.1":
            large = http.server.ThreadingHTTPServer(("127.0.0.1", other.port), LargeHandler)
            threading.Thread(target=large.serve_forever, daemon=True).start()
        http.server.ThreadingHTTPServer(("127.0.0.1", options.port), PlainHandler if options.plain else Handler).serve_forever()


if __name__ == "__main__":
    main()
