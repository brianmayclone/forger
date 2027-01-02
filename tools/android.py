#!/usr/bin/env python3
"""Make the package for Android from the sources. Needs the Android SDK, the
NDK and Java, but neither Gradle nor Android Studio.

    tools/android.py [--test] [TARGET...]

Targets are arm64-v8a, the one that is handed out, and x86_64 for emulators.
The result is dist/forger-android-unsigned.apk, see tools/sign_apk.py. With
--test the package may be looked into and takes updates without TLS.
Never hand that one out.
"""
import argparse
import os
import pathlib
import re
import shutil
import subprocess
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
HERE = ROOT / "packaging" / "android"
WORK = ROOT / "target" / "android"
DIST = ROOT / "dist"
ICONS = ROOT / "anyos" / "assets" / "platform-icons" / "forger"
LEAST = 26
TARGETS = {"arm64-v8a": "aarch64-linux-android", "x86_64": "x86_64-linux-android"}
# The linker of Android wants whole pages, newer phones have larger ones.
PAGE = 16384


def run(*command, **more):
    subprocess.run([str(c) for c in command], check=True, **more)


def newest(folder):
    numbers = lambda p: [int(n) for n in re.findall(r"\d+", p.name)]
    found = sorted((p for p in folder.glob("*") if re.fullmatch(r"(android-)?[\d.]+", p.name)), key=numbers)
    return found[-1] if found else sys.exit(f"nothing in {folder}")


def version():
    """Name and number. Android takes only a higher number as newer."""
    name = os.environ.get("FORGER_TAG", "").removeprefix("v") or "0.0.1"
    major, minor, patch = (int(n) for n in name.split("."))
    return name, major * 100_000_000 + minor * 1_000_000 + patch


def library(kind, ndk):
    target = TARGETS[kind]
    tools = ndk / "toolchains" / "llvm" / "prebuilt" / "linux-x86_64" / "bin"
    clang = tools / f"{target}{LEAST}-clang"
    cargo = pathlib.Path(os.environ.get("CARGO_HOME") or pathlib.Path.home() / ".cargo")
    flags = [f"--remap-path-prefix={cargo}=/cargo", f"--remap-path-prefix={ROOT}=/forger", "-C", f"link-arg=-Wl,-z,max-page-size={PAGE}"]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    env[f"CARGO_TARGET_{target.upper().replace('-', '_')}_LINKER"] = str(clang)
    under = target.replace("-", "_")
    env[f"CC_{under}"], env[f"AR_{under}"] = str(clang), str(tools / "llvm-ar")
    run("cargo", "build", "--release", "--locked", "--target", target, "-p", "forger_android", cwd=ROOT, env=env)
    return ROOT / "target" / target / "release" / "libforger_game.so"


def resources(tools, platform, test):
    """Compiles pictures, words and the manifest. Gives the first package."""
    pictures = WORK / "pictures" / "drawable-xxxhdpi"
    pictures.mkdir(parents=True)
    for part in ["foreground", "background"]:
        shutil.copy2(ICONS / f"android-{part}.png", pictures / f"icon_{part}.png")
    for name, folder in [("words", HERE / "res"), ("icons", WORK / "pictures")]:
        run(tools / "aapt2", "compile", "--dir", folder, "-o", WORK / f"{name}.zip")
    name, number = version()
    manifest = WORK / "AndroidManifest.xml"
    text = (HERE / "AndroidManifest.xml").read_text()
    if test:
        text = text.replace("<application", '<application android:debuggable="true" android:usesCleartextTraffic="true"', 1)
    manifest.write_text(text)
    first = WORK / "first.apk"
    run(tools / "aapt2", "link", "-I", platform, "--manifest", manifest, "--java", WORK / "made", "--version-code", number, "--version-name", name,
        "-o", first, WORK / "words.zip", WORK / "icons.zip")
    return first


def program(tools, platform):
    classes = WORK / "classes"
    sources = [*(HERE / "java").rglob("*.java"), *(WORK / "made").rglob("*.java")]
    run("javac", "-nowarn", "-Xlint:-options", "-source", "11", "-target", "11", "-encoding", "UTF-8", "-classpath", platform, "-d", classes, *sources)
    run(tools / "d8", "--release", "--min-api", LEAST, "--lib", platform, "--output", WORK, *classes.rglob("*.class"))
    return WORK / "classes.dex"


class Package:
    """A ZIP file with its large parts where Android can use them in place."""

    def __init__(self, path):
        self.zip = zipfile.ZipFile(path, "w")

    def add(self, name, data, packed=True, whole=4):
        info = zipfile.ZipInfo(name, (1981, 1, 1, 1, 1, 2))
        info.external_attr = 0o644 << 16
        info.compress_type = zipfile.ZIP_DEFLATED if packed else zipfile.ZIP_STORED
        if not packed:
            begin = self.zip.fp.tell() + 30 + len(name.encode())
            room = -begin % whole
            # An extra field has four bytes of its own.
            room += whole if 0 < room < 4 else 0
            if room:
                info.extra = b"\x35\xd9" + (room - 4).to_bytes(2, "little") + bytes(room - 4)
        self.zip.writestr(info, data)

    def close(self):
        self.zip.close()


def papers():
    texts = subprocess.run([sys.executable, ROOT / "tools" / "licenses.py", "--texts"], check=True, stdout=subprocess.PIPE).stdout
    yield "THIRD-PARTY-LICENSES.txt", texts
    for path in [ROOT / "LICENSE", ROOT / "THIRD-PARTY.md", ROOT / "anyos" / "COMMIT"]:
        yield path.name, path.read_bytes()


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--test", action="store_true")
    options.add_argument("targets", nargs="*", default=["arm64-v8a"])
    options = options.parse_args()
    sdk = pathlib.Path(os.environ.get("ANDROID_HOME") or os.environ["ANDROID_SDK_ROOT"])
    tools, platform = newest(sdk / "build-tools"), newest(sdk / "platforms") / "android.jar"
    ndk = pathlib.Path(os.environ.get("ANDROID_NDK_HOME") or newest(sdk / "ndk"))
    libraries = {kind: library(kind, ndk) for kind in options.targets}
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir(parents=True)
    DIST.mkdir(exist_ok=True)
    first = resources(tools, platform, options.test)
    dex = program(tools, platform)
    result = DIST / "forger-android-unsigned.apk"
    package = Package(result)
    with zipfile.ZipFile(first) as made:
        for name in made.namelist():
            # Android reads the table in place.
            package.add(name, made.read(name), packed=name != "resources.arsc" and not name.endswith(".png"))
    package.add("classes.dex", dex.read_bytes())
    for kind, path in libraries.items():
        package.add(f"lib/{kind}/libforger_game.so", path.read_bytes(), packed=False, whole=PAGE)
    for name, data in papers():
        package.add(f"assets/{name}", data)
    data = ROOT / "data"
    for path in sorted(p for p in data.rglob("*") if p.is_file()):
        # The game reads them out of the package, see android/pack.rs.
        package.add(f"assets/data/{path.relative_to(data).as_posix()}", path.read_bytes(), packed=False)
    package.close()
    print(f"{result}: {result.stat().st_size / 1e6:.1f} MB, version {version()}")


if __name__ == "__main__":
    main()
