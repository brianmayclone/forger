#!/usr/bin/env python3
"""Write THIRD-PARTY.md: every crate that ends up in the program."""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = [
    "x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnullvm", "aarch64-pc-windows-gnullvm",
    "aarch64-apple-darwin", "x86_64-apple-darwin",
]


def main():
    crates = {}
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
    lines = ["# Crates in Forger", "", "Written by `tools/licenses.py`, for all systems together.", "", "| Crate | Version | License |", "|---|---|---|"]
    for (name, version), (terms, link) in sorted(crates.items()):
        lines.append(f"| {f'[{name}]({link})' if link else name} | {version} | {terms} |")
    (ROOT / "THIRD-PARTY.md").write_text("\n".join(lines) + "\n")
    print(len(crates), "crates;", ", ".join(sorted({t for t, _ in crates.values()})))


if __name__ == "__main__":
    main()
