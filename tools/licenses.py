#!/usr/bin/env python3
"""Write THIRD-PARTY.md: every crate that ends up in the program.

With --texts the license texts of all of them go to the output instead.
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = [
    "x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnullvm", "aarch64-pc-windows-gnullvm",
    "aarch64-apple-darwin", "x86_64-apple-darwin",
]


def texts(folders):
    """Every text once, below the crates that have it."""
    found = {}
    for crate, folder in sorted(folders.items()):
        files = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE"))]
        for file in files:
            found.setdefault(file.read_text("utf-8", "replace").strip(), []).append(" ".join(crate))
        if not files:
            found.setdefault("No text in the package, see THIRD-PARTY.md for the license.", []).append(" ".join(crate))
    # Code that is no crate.
    client = ROOT / "crates" / "libgl_client" / "src"
    found[(client / "smaa" / "LICENSE.txt").read_text("utf-8").strip()] = ["SMAA"]
    notes = (ROOT / "anyos" / "apps" / "forger" / "src" / "render" / "fsr.rs").read_text("utf-8").splitlines()
    notes = [line[4:] for line in notes if line.startswith("//!")]
    found["\n".join(notes[next(i for i, line in enumerate(notes) if line.startswith("Copyright")):])] = ["FidelityFX Super Resolution"]
    return "\n\n".join(f"{'=' * 78}\n{', '.join(dict.fromkeys(names))}\n{'=' * 78}\n\n{text}" for text, names in found.items()) + "\n"


def main():
    crates, folders = {}, {}
    for target in TARGETS:
        about = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", target], cwd=ROOT))
        packages = {p["id"]: p for p in about["packages"]}
        nodes = {n["id"]: n for n in about["resolve"]["nodes"]}
        todo, seen = list(about["workspace_members"]), set()
        while todo:
            one = todo.pop()
            if one in seen:
                continue
            seen.add(one)
            # Tools for building do not get into the program.
            todo += [d["pkg"] for d in nodes[one]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
            if packages[one]["source"]:
                p = packages[one]
                crates[p["name"], p["version"]] = (p["license"] or "?").replace("/", " OR "), p["repository"] or ""
                folders[p["name"], p["version"]] = pathlib.Path(p["manifest_path"]).parent
    if "--texts" in sys.argv:
        sys.stdout.buffer.write(texts(folders).encode())
        return
    lines = ["# Crates in Forger", "", "Written by `tools/licenses.py`, for all systems together.", "", "| Crate | Version | License |", "|---|---|---|"]
    for (name, version), (terms, link) in sorted(crates.items()):
        lines.append(f"| {f'[{name}]({link})' if link else name} | {version} | {terms} |")
    (ROOT / "THIRD-PARTY.md").write_text("\n".join(lines) + "\n")
    print(len(crates), "crates;", ", ".join(sorted({t for t, _ in crates.values()})))


if __name__ == "__main__":
    main()
