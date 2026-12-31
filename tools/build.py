#!/usr/bin/env python3
"""Build the program for some systems the way it is handed out.

    tools/build.py x86_64-pc-windows-gnullvm aarch64-pc-windows-gnullvm

Like `cargo build --release`, but the paths of this computer stay out of it.
FORGER_TAG is the name of the release, such as v0.5.13. Only programs
with a name look for newer ones.
"""
import os
import pathlib
import subprocess
import mac_angle
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def main():
    cargo = pathlib.Path(os.environ.get("CARGO_HOME") or pathlib.Path.home() / ".cargo")
    for target in sys.argv[1:]:
        flags = [f"--remap-path-prefix={cargo}=/cargo", f"--remap-path-prefix={ROOT}=/forger"]
        # These replace the flags in .cargo/config.toml.
        if "windows" in target:
            flags += ["-C", "target-feature=+crt-static"]
        env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
        # One after the other: together the server would get the window, too.
        for package in ["forger", "forger_server"]:
            args = ["cargo", "build", "--release", "--locked", "--target", target, "-p", package]
            if target.endswith("-apple-darwin") and package == "forger" and mac_angle.source():
                args.extend(["--features", "angle"])
            subprocess.run(args, cwd=ROOT, env=env, check=True)


if __name__ == "__main__":
    main()
