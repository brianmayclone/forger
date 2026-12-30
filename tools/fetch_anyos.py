#!/usr/bin/env python3
"""Bring the parts of anyOS that the game needs into ./anyos and apply ./patches.

Without options the newest commit of anyOS main is fetched. --from (or
ANYOS_DIR) copies from a local folder instead, --commit takes a fixed commit.
The commit in use is written to anyos/COMMIT.
"""
import argparse
import os
import pathlib
import shutil
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = ROOT / "anyos"
URL = "https://github.com/brianmayclone/anyos.git"
PATHS = [
    "LICENSE",
    "apps/forger",
    "assets/platform-icons/forger",
    "libs/libgl/src/rasterizer/terrain.glsl",
    "libs/libforger",
    "libs/libnoise",
    "libs/libphysics",
    "libs/libsynth",
    # The libraries above name them for anyOS, nothing of them is built here.
    "libs/libgpu_abi",
    "libs/libheap",
    "libs/libsyscall",
    "libs/libtls",
    "libs/stdlib/src",
    "sysroot/System/etc/ssl/roots.bin",
    "sysroot/System/fonts/LICENSE-EBGaramond.txt",
    "sysroot/System/fonts/LICENSE-Inter.txt",
    "sysroot/System/fonts/eb-garamond.ttf",
    "sysroot/System/fonts/inter-bold.ttf",
    "sysroot/System/fonts/inter-regular.ttf",
    "sysroot/System/translations",
    "tools/forger-textures",
]


def run(*command, cwd=None):
    done = subprocess.run(command, cwd=cwd, check=True, stdout=subprocess.PIPE, text=True)
    return done.stdout.strip()


def from_folder(source):
    for path in PATHS:
        old, new = source / path, TARGET / path
        new.parent.mkdir(parents=True, exist_ok=True)
        if old.is_dir():
            # Use fresh timestamps so Cargo notices changes from older checkouts.
            shutil.copytree(old, new, copy_function=shutil.copy)
        else:
            shutil.copy(old, new)
    commit = run("git", "rev-parse", "HEAD", cwd=source)
    changed = run("git", "status", "--porcelain", "--", *PATHS, cwd=source)
    return commit + ("+local" if changed else "")


def from_network(commit):
    TARGET.mkdir()
    git = ["git", "-c", "core.autocrlf=false", "-c", "core.longpaths=true"]
    run(*git, "init", "-q", cwd=TARGET)
    run(*git, "sparse-checkout", "set", "--no-cone", *("/" + p for p in PATHS), cwd=TARGET)
    run(*git, "fetch", "-q", "--depth=1", "--filter=blob:none", URL, commit, cwd=TARGET)
    run(*git, "checkout", "-q", "FETCH_HEAD", cwd=TARGET)
    commit = run("git", "rev-parse", "HEAD", cwd=TARGET)
    # The sources end up as plain files, whatever way they came.
    shutil.rmtree(TARGET / ".git", onerror=writable)
    return commit


def writable(remove, path, _):
    os.chmod(path, 0o700)
    remove(path)


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--from", dest="folder", default=os.environ.get("ANYOS_DIR"))
    options.add_argument("--commit", default=os.environ.get("ANYOS_COMMIT") or "main")
    options = options.parse_args()
    if TARGET.exists():
        shutil.rmtree(TARGET, onerror=writable)
    if options.folder:
        commit = from_folder(pathlib.Path(options.folder).resolve())
    else:
        commit = from_network(options.commit)
    for patch in sorted((ROOT / "patches").glob("*.patch")):
        # A patch that anyOS has taken over in the meantime is skipped.
        # Without this git would look for a repository around the folder.
        limits = dict(os.environ, GIT_CEILING_DIRECTORIES=str(ROOT.parent), GIT_DIR=str(ROOT / "anyos" / ".none"))
        def git(*how):
            return subprocess.run(["git", "apply", "-p1", *how, str(patch)], cwd=TARGET, env=limits, capture_output=True, text=True)
        if git("--check").returncode == 0:
            git().check_returncode()
            print(f"applied {patch.name}")
        elif git("--check", "-R").returncode == 0:
            print(f"{patch.name} is part of anyOS now and can be deleted")
        else:
            raise SystemExit(f"{patch.name} does not fit anyOS {commit}:\n{git('--check').stderr}")
    (TARGET / "COMMIT").write_text(commit + "\n")
    print(f"anyOS {commit}")


if __name__ == "__main__":
    main()
