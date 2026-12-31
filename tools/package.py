#!/usr/bin/env python3
"""Make installers from a finished build, see tools/build.py. They go to ./dist.

    tools/package.py aarch64-pc-windows-gnullvm

Windows gets a setup program (needs makensis), Linux a package for Debian and
Ubuntu and an archive for all others, macOS a disk image.
"""
import os
import pathlib
import plistlib
import mac_angle
import shutil
import subprocess
import sys
import tarfile
import zipfile
try:
    import tomllib
except ImportError:  # Python before 3.11
    import tomli as tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
ICONS = ROOT / "anyos" / "assets" / "platform-icons" / "forger"
# A release has its number from FORGER_TAG, see tools/build.py.
VERSION = os.environ.get("FORGER_TAG", "").removeprefix("v") or tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]

PACKAGING = ROOT / "packaging"


def papers(folder):
    """Licenses, and which anyOS this was built from."""
    for name in ["LICENSE", "THIRD-PARTY.md"]:
        shutil.copy2(ROOT / name, folder)
    texts = subprocess.run([sys.executable, ROOT / "tools" / "licenses.py", "--texts"], check=True, stdout=subprocess.PIPE).stdout
    (folder / "THIRD-PARTY-LICENSES.txt").write_bytes(texts)
    shutil.copy2(ROOT / "anyos" / "COMMIT", folder / "ANYOS-COMMIT.txt")


def program(target, name):
    return ROOT / "target" / target / "release" / name


def dlss(target, folder):
    """What a version with DLSS brings along, see tools/fetch_dlss.py."""
    kit = os.environ.get("FORGER_NGX")
    if kit:
        kit = pathlib.Path(kit)
        shutil.copy2(kit / "lib" / f"Windows_{target.split('-')[0]}" / "rel" / "nvngx_dlss.dll", folder)
        shutil.copy2(kit / "LICENSE.txt", folder / "NVIDIA-DLSS-LICENSE.txt")


def windows(target, name):
    folder = DIST / name
    folder.mkdir()
    shutil.copy2(program(target, "forger.exe"), folder / "Forger.exe")
    shutil.copytree(ROOT / "data", folder / "data")
    papers(folder)
    dlss(target, folder)
    # The setup program itself runs on both processors.
    values = {"FOLDER": folder, "OUTPUT": DIST / f"{name}-setup.exe", "VERSION": VERSION, "ICON": ICONS / "windows.ico"}
    subprocess.run(["makensis", "-V2", *(f"-D{k}={v}" for k, v in values.items()), PACKAGING / "windows.nsi"], check=True)
    update(folder, name)


def update(folder, name):
    """What the game loads by itself when it is older, see crates/update."""
    with tarfile.open(DIST / f"{name}-update.tar.gz", "w:gz") as pack:
        pack.add(folder, name)


def linux(target, name):
    folder = DIST / name
    folder.mkdir()
    shutil.copy2(program(target, "forger"), folder)
    shutil.copytree(ROOT / "data", folder / "data")
    shutil.copy2(ICONS / "linux-512.png", folder / "forger.png")
    shutil.copy2(ICONS / "linux.svg", folder / "forger.svg")
    shutil.copy2(PACKAGING / "forger.desktop", folder)
    papers(folder)
    with tarfile.open(DIST / f"{name}.tar.gz", "w:gz") as pack:
        pack.add(folder, name)
    debian(folder, name)


def debian(files, name):
    """For Debian, Ubuntu and their relatives."""
    root = DIST / f"{name}-deb"
    share = root / "usr" / "share"
    for old, new in [
        (files / "data", share / "forger"),
        (files / "forger", root / "usr" / "bin" / "forger"),
        (files / "forger.desktop", share / "applications" / "forger.desktop"),
        (files / "forger.png", share / "icons" / "hicolor" / "512x512" / "apps" / "forger.png"),
        (files / "forger.svg", share / "icons" / "hicolor" / "scalable" / "apps" / "forger.svg"),
        (files / "LICENSE", share / "doc" / "forger" / "copyright"),
        (files / "THIRD-PARTY-LICENSES.txt", share / "doc" / "forger" / "THIRD-PARTY-LICENSES.txt"),
        (files / "ANYOS-COMMIT.txt", share / "doc" / "forger" / "ANYOS-COMMIT.txt"),
    ]:
        new.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(old, new) if old.is_dir() else shutil.copy2(old, new)
    for path in [root, *root.rglob("*")]:
        path.chmod(0o755 if path.is_dir() or path.name == "forger" and path.parent.name == "bin" else 0o644)
    size = sum(f.stat().st_size for f in root.rglob("*") if f.is_file()) // 1024
    (root / "DEBIAN").mkdir()
    (root / "DEBIAN" / "control").write_text(f"""Package: forger
Version: {VERSION}
Architecture: amd64
Maintainer: anyOS contributors <anyos@developers.invalid>
Installed-Size: {size}
Section: games
Priority: optional
Homepage: https://github.com/brianmayclone/forger
Depends: libc6 (>= 2.35), libgcc-s1, libasound2t64 | libasound2, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Description: voxel game of anyOS
 Build, craft and explore, alone or with others in the local network.
""")
    subprocess.run(["dpkg-deb", "--root-owner-group", "--build", root, DIST / f"{name}.deb"], check=True, stdout=subprocess.DEVNULL)
    shutil.rmtree(root)


def server(target, system, arch):
    """The program without a window, and what makes it a service."""
    name = f"forger-server-{system}-{arch}"
    folder = DIST / name
    folder.mkdir()
    exe = "forger-server.exe" if system == "windows" else "forger-server"
    shutil.copy2(program(target, exe), folder)
    shutil.copy2(ROOT / "docs" / "server.md", folder / "README.md")
    papers(folder)
    helpers = {"windows": ["install-service.cmd", "uninstall-service.cmd"], "macos": ["install-service.sh"], "linux": ["forger-server.service"]}
    for helper in helpers[system]:
        shutil.copy2(PACKAGING / "server" / helper, folder)
    if system == "windows":
        with zipfile.ZipFile(DIST / f"{name}.zip", "w", zipfile.ZIP_DEFLATED) as pack:
            for file in sorted(folder.iterdir()):
                pack.write(file, f"{name}/{file.name}")
        return
    if system == "macos":
        subprocess.run(["codesign", "--force", "--sign", "-", folder / exe], check=True)
    with tarfile.open(DIST / f"{name}.tar.gz", "w:gz") as pack:
        pack.add(folder, name)
    if system == "linux":
        server_debian(folder, name)


def server_debian(files, name):
    root = DIST / f"{name}-deb"
    doc = root / "usr" / "share" / "doc" / "forger-server"
    for old, new in [
        (files / "forger-server", root / "usr" / "bin" / "forger-server"),
        (files / "forger-server.service", root / "usr" / "lib" / "systemd" / "system" / "forger-server.service"),
        (PACKAGING / "server" / "sysusers.conf", root / "usr" / "lib" / "sysusers.d" / "forger-server.conf"),
        (files / "LICENSE", doc / "copyright"),
        *((files / paper, doc / paper) for paper in ["README.md", "THIRD-PARTY-LICENSES.txt", "ANYOS-COMMIT.txt"]),
    ]:
        new.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(old, new)
    (root / "DEBIAN").mkdir()
    for script in ["postinst", "prerm"]:
        shutil.copy2(PACKAGING / "server" / script, root / "DEBIAN")
    for path in [root, *root.rglob("*")]:
        path.chmod(0o755 if path.is_dir() or path.parent.name in ["bin", "DEBIAN"] else 0o644)
    size = sum(f.stat().st_size for f in root.rglob("*") if f.is_file()) // 1024
    (root / "DEBIAN" / "control").write_text(f"""Package: forger-server
Version: {VERSION}
Architecture: amd64
Maintainer: anyOS contributors <anyos@developers.invalid>
Installed-Size: {size}
Section: games
Priority: optional
Homepage: https://github.com/brianmayclone/forger
Depends: libc6 (>= 2.35), libgcc-s1, systemd
Description: server for the voxel game Forger
 Keeps a world running for others, without window and sound. The service is
 started with: systemctl enable --now forger-server
""")
    (root / "DEBIAN" / "control").chmod(0o644)
    subprocess.run(["dpkg-deb", "--root-owner-group", "--build", root, DIST / f"{name}.deb"], check=True, stdout=subprocess.DEVNULL)
    shutil.rmtree(root)


def icns(to):
    """macOS wants every size in one file."""
    sizes = ROOT / "target" / "forger.iconset"
    shutil.rmtree(sizes, ignore_errors=True)
    sizes.mkdir(parents=True)
    for points in [16, 32, 128, 256, 512]:
        for scale, end in [(1, ""), (2, "@2x")]:
            side = str(points * scale)
            out = sizes / f"icon_{points}x{points}{end}.png"
            subprocess.run(["sips", "-z", side, side, ICONS / "macos-ios-1024.png", "--out", out], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["iconutil", "-c", "icns", sizes, "-o", to], check=True)


def mac(target, name):
    folder = DIST / name
    app = folder / "Forger.app"
    inside = app / "Contents"
    (inside / "MacOS").mkdir(parents=True)
    (inside / "Resources").mkdir()
    shutil.copy2(program(target, "forger"), inside / "MacOS" / "forger")
    mac_angle.install(target, inside)
    icns(inside / "Resources" / "forger.icns")
    shutil.copytree(ROOT / "data", inside / "Resources" / "data")
    papers(folder)
    about = {
        "CFBundleExecutable": "forger",
        "CFBundleIconFile": "forger",
        "CFBundleIdentifier": "org.anyos.forger",
        "CFBundleName": "Forger",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": VERSION,
        "CFBundleVersion": VERSION,
        "LSApplicationCategoryType": "public.app-category.games",
        "LSMinimumSystemVersion": "11.0",
        "NSHighResolutionCapable": True,
        "NSLocalNetworkUsageDescription": "Forger finds games in your local network.",
    }
    (inside / "Info.plist").write_bytes(plistlib.dumps(about))
    # Signed without a name: the program starts, macOS still warns.
    subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
    update(folder, name)
    # The usual window: drag the game onto the folder.
    (folder / "Applications").symlink_to("/Applications")
    subprocess.run(["hdiutil", "create", "-quiet", "-volname", "Forger", "-srcfolder", folder, "-format", "UDZO", "-ov", DIST / f"{name}.dmg"], check=True)


def main():
    target = sys.argv[1]
    arch = {"x86_64": "x64", "aarch64": "arm64"}[target.split("-")[0]]
    system, pack = next(v for k, v in {"windows": ("windows", windows), "linux": ("linux", linux), "darwin": ("macos", mac)}.items() if k in target)
    # Without the version, so links to the newest release stay the same.
    name = f"forger-{system}-{arch}"
    DIST.mkdir(exist_ok=True)
    names = [f"{name}*", f"forger-server-{system}-{arch}*"]
    for old in [f for n in names for f in DIST.glob(n)]:
        shutil.rmtree(old) if old.is_dir() else old.unlink()
    pack(target, name)
    server(target, system, arch)
    for made in sorted(f for n in names for f in DIST.glob(n) if f.is_file()):
        print(f"{made.name}: {made.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
