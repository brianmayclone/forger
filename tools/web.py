#!/usr/bin/env python3
"""Put the version for browsers together in dist/web, or show it.

    tools/web.py           build the program and pack everything
    tools/web.py --serve   and offer it on http://127.0.0.1:8765

Needs `rustup target add wasm32-wasip1-threads` and ./data, see tools/data.py.
A real server has to send the two headers in HEADERS for all files.
"""
import argparse
import gzip
import hashlib
import http.server
import json
import pathlib
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "wasm32-wasip1-threads"
OUT = ROOT / "dist" / "web"
# Without them browsers give no memory to threads.
HEADERS = {"Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp"}
# The game starts without these and shows them once they are there.
LATER = {"textures/colors.tex", "textures/slopes.tex"}


def pack(job):
    path, source = job
    content = source.read_bytes()
    # The same content has the same name, so browsers may keep it.
    name = f"files/{hashlib.sha256(content).hexdigest()[:20]}.gz"
    kept = ROOT / "target" / "web" / name
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        new = kept.with_suffix(".new")
        new.write_bytes(gzip.compress(content, 9, mtime=0))
        new.rename(kept)
    shutil.copyfile(kept, OUT / name)
    about = {"path": path, "name": name, "size": len(content), "packed": kept.stat().st_size}
    return about | ({"later": True} if path.removeprefix("data/") in LATER else {})


def build():
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET, "-p", "forger"], cwd=ROOT, check=True)
    shutil.rmtree(OUT, ignore_errors=True)
    shutil.copytree(ROOT / "web", OUT)
    (OUT / "files").mkdir()
    shutil.copy2(ROOT / "docs" / "images" / "icon.png", OUT / "icon.png")
    data = ROOT / "data"
    jobs = [("forger.wasm", ROOT / "target" / TARGET / "release" / "forger.wasm")]
    jobs += [(f"data/{f.relative_to(data).as_posix()}", f) for f in sorted(data.rglob("*")) if f.is_file()]
    with ThreadPoolExecutor(4) as many:
        files = list(many.map(pack, jobs))
    (OUT / "files.json").write_text(json.dumps({"files": files}))
    first = sum(f["packed"] for f in files if "later" not in f)
    print(f"dist/web: {first / 1e6:.1f} MB until the start, {sum(f['packed'] for f in files) / 1e6:.1f} MB in all")


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript", ".gz": "application/octet-stream"}

    def __init__(self, *args):
        super().__init__(*args, directory=OUT)

    def end_headers(self):
        for name, value in HEADERS.items():
            self.send_header(name, value)
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def log_message(self, *_):
        pass


def main():
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--serve", action="store_true")
    options.add_argument("--no-build", action="store_true")
    options.add_argument("--port", type=int, default=8765)
    options = options.parse_args()
    if not options.no_build:
        build()
    if options.serve:
        print(f"http://127.0.0.1:{options.port}", flush=True)
        http.server.ThreadingHTTPServer(("127.0.0.1", options.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
