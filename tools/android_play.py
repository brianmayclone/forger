#!/usr/bin/env python3
"""Play the version for Android on the emulator that runs, with real touches.

    tools/android_play.py PACKAGES OUTPUT-FOLDER

PACKAGES has the package forger-v0.0.1.apk, the programs forger and
forger-server of this computer, data/ of the game and site/, a release 0.0.2 to update
to, as .github/workflows/android.yml makes them. Every step leaves a picture.
Ends with an error if a step fails, but goes on with the others.
"""
import functools
import http.server
import os
import pathlib
import re
import struct
import subprocess
import shutil
import socket
import sys
import threading
import time

ADB = str(pathlib.Path(os.environ.get("ANDROID_HOME", "/opt/android")) / "platform-tools" / "adb")
APP = "io.github.brianmayclone.forger"
PORT = 8099
WORLD, WRITES = 1, 4
# Seconds after the start when both take their picture.
SECONDS = 100
SCENES = {"lake": "--showcase --hour=11 --weather=0", "village": "--showcase --land=9 --hour=11 --weather=0", "evening": "--showcase --hour=18 --weather=0"}
# Menus of the game in its own points, see menu.rs.
LEFT, LOGO, LINE, ENTRIES = 44, 119, 58, 5


def adb(*args, check=True, text=True, data=None):
    done = subprocess.run([ADB, *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, input=data, timeout=400)
    if check and done.returncode:
        raise RuntimeError(f"adb {' '.join(args)}: {done.stdout.decode(errors='replace')[-600:]}")
    return done.stdout.decode(errors="replace") if text else done.stdout


def shell(line, **more):
    return adb("shell", line, **more)


class Site(http.server.SimpleHTTPRequestHandler):
    """A release page as GitHub has it."""

    def do_HEAD(self):
        if self.path == "/latest":
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.1:{PORT}/tag/v0.0.2")
            self.end_headers()
        else:
            super().do_HEAD()

    def log_message(self, *_):
        pass


class Play:
    def __init__(self, out):
        self.out, self.failed, self.size = out, [], (0, 0)

    def step(self, name, work):
        begin = time.monotonic()
        try:
            work()
            print(f"ok      {name} ({time.monotonic() - begin:.0f} s)", flush=True)
        except Exception as why:
            self.failed.append(name)
            print(f"FAILED  {name}: {why}", flush=True)
            self.picture(f"failed-{name.replace(' ', '-')}")

    def picture(self, name):
        png = subprocess.run([ADB, "exec-out", "screencap", "-p"], stdout=subprocess.PIPE, timeout=120).stdout
        png = png[png.find(b"\x89PNG"):]
        (self.out / f"{name}.png").write_bytes(png)
        self.size = struct.unpack(">II", png[16:24])

    def log(self):
        return shell(f"run-as {APP} cat files/.forger/forger.log", check=False)

    def state(self):
        """The newest line about the picture: what is on it and its scale."""
        found = re.findall(r"state (\d+), ([\d.]+) per point, (\d+) fields", self.log())
        return (int(found[-1][0]), float(found[-1][1]), int(found[-1][2])) if found else None

    def until(self, what, done, seconds):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if done():
                return
            time.sleep(2)
        raise RuntimeError(f"{what} did not happen in {seconds} s. {self.log()[-900:]}")

    def alive(self):
        return bool(shell(f"pidof {APP}", check=False).strip())

    def start(self, *variables):
        shell(f"am force-stop {APP}")
        text = "\n".join(["FORGER_TELL=1", *variables]) + "\n"
        adb("shell", f"run-as {APP} sh -c 'mkdir -p files; cat > files/test-variables'", data=text.encode())
        shell(f"am start -W -n {APP}/.Game")

    def ready(self):
        self.until("the first page", lambda: self.state() is not None, 300)
        time.sleep(8)

    def tap(self, x, y):
        """A place in points of the game."""
        k = self.state()[1]
        shell(f"input tap {round(x * k)} {round(y * k)}")

    def points(self):
        self.picture("now")
        k = self.state()[1]
        return self.size[0] / k, self.size[1] / k

    def press(self, words, name, seconds):
        """A button of Android with these words."""
        end = time.monotonic() + seconds
        while True:
            shell("uiautomator dump /sdcard/ui.xml", check=False)
            ui = shell("cat /sdcard/ui.xml", check=False)
            found = re.search(rf'(?i)text="{words}"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', ui)
            if found:
                break
            if time.monotonic() > end:
                raise RuntimeError(f"no button {words}: {re.findall('text=.([^ ]+)', ui)[:30]} {self.log()[-500:]}")
            time.sleep(2)
        self.picture(name)
        a, b, c, d = map(int, found.groups())
        shell(f"input tap {(a + c) // 2} {(b + d) // 2}")
        time.sleep(1)

    def entry(self, number):
        _, high = self.points()
        top = max(12, (high - LOGO - 36 - ENTRIES * LINE) / 2) + LOGO + 36
        self.tap(LEFT + 80, top + number * LINE + 24)


def main():
    packages, out = map(pathlib.Path, sys.argv[1:])
    out.mkdir(exist_ok=True)
    site = functools.partial(Site, directory=packages / "site")
    threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", PORT), site).serve_forever, daemon=True).start()
    play = Play(out)
    old = int(shell("getprop ro.build.version.sdk").strip()) < 30
    updates = f"FORGER_UPDATES=http://127.0.0.1:{PORT}"

    def install():
        adb("install", "-r", str(packages / "forger-v0.0.1.apk"))
        adb("reverse", f"tcp:{PORT}", f"tcp:{PORT}")
        shell("settings put global window_animation_scale 0; settings put system accelerometer_rotation 0; settings put system user_rotation 1")
        shell("settings put secure immersive_mode_confirmations confirmed")

    def title():
        play.start()
        play.ready()
        play.picture("1-title")

    def world():
        play.entry(0)
        play.until("the list of worlds", lambda: play.state()[2] == 1, 60)
        wide, high = play.points()
        w, h = min(620, wide - 24), min(520, high - 24)
        x, y = (wide - w) / 2 + 24, (high - h) / 2 + 74
        play.tap(x + 60, y + 16)
        time.sleep(4)
        play.picture("2-keyboard")
        shell("input text Emulator")
        time.sleep(3)
        play.picture("3-name")
        shell("input keyevent ENTER")
        play.until("the world", lambda: play.state()[0] & WORLD, 300)
        time.sleep(40)
        play.picture("4-world")

    def walk():
        w, h = play.size
        shell(f"input swipe {w // 6} {h * 3 // 4} {w // 6} {h // 3} 6000")
        play.picture("5-walked")
        shell(f"input swipe {w * 2 // 3} {h // 2} {w // 2} {h * 2 // 3} 800")
        shell(f"input swipe {w * 2 // 3} {h // 3} {w * 2 // 3} {h // 3} 5000")
        time.sleep(3)
        play.picture("6-dug")
        if not play.alive():
            raise RuntimeError("the game is gone")

    def away():
        saved = lambda: shell(f"run-as {APP} sh -c 'cat files/.forger/worlds/*/* | md5sum; ls files/.forger/worlds'", check=False)
        before = saved()
        shell("input keyevent HOME")
        time.sleep(4)
        after = saved()
        if "Emulator" not in shell(f"run-as {APP} grep -rl Emulator files/.forger && echo Emulator", check=False) or after == before:
            raise RuntimeError(f"nothing was saved: {after[-300:]}")
        shell(f"am start -W -n {APP}/.Game")
        time.sleep(10)
        play.picture("7-back")
        if not play.alive():
            raise RuntimeError("the game is gone")

    def killed():
        shell("input keyevent HOME")
        end = time.monotonic() + 90
        while play.alive():
            # Older versions wait until the app has been away for a while.
            if time.monotonic() > end:
                raise RuntimeError("Android did not end the game")
            time.sleep(4)
            shell(f"am kill {APP}")
        shell(f"am start -W -n {APP}/.Game")
        play.ready()
        play.entry(0)
        time.sleep(6)
        play.picture("8-worlds")
        if "Emulator" not in shell(f"run-as {APP} grep -rl Emulator files/.forger", check=False) and not shell(f"run-as {APP} grep -rl Emulator files/.forger", check=False).strip():
            raise RuntimeError("the world is gone")

    def turned():
        shell("settings put system user_rotation 0")
        time.sleep(8)
        play.picture("9-other-way")
        shell("settings put system user_rotation 1")
        time.sleep(4)

    def water():
        play.start("FORGER_ARGS=--showcase --hour=11")
        play.until("the showcase", lambda: (play.state() or [0])[0] & WORLD, 300)
        time.sleep(60)
        play.picture("10-showcase")

    def visit():
        """A world on a computer, with a password, and a network that goes away."""
        home = pathlib.Path("server-home").resolve()
        shutil.rmtree(home, ignore_errors=True)
        (home / ".forger").mkdir(parents=True)
        (home / ".forger" / "server.conf").write_text("password = emulator\n")
        program = (packages / "forger-server").resolve()
        program.chmod(0o755)
        log = out / "server.log"
        with log.open("w") as file:
            server = subprocess.Popen([program], stdout=file, stderr=subprocess.STDOUT, env=dict(os.environ, HOME=str(home)))
        said = lambda what: log.read_text(errors="replace").count(what)
        try:
            play.until("the server", lambda: said("serving"), 120)
            play.start("FORGER_ARGS=--join=10.0.2.2 --password=emulator")
            play.until("the visit", lambda: said("joined"), 300)
            play.until("the world of the server", lambda: (play.state() or [0])[0] & WORLD, 120)
            time.sleep(20)
            play.picture("v1-visit")
            if old:
                # This emulator has no order to take the network away.
                return
            shell("cmd connectivity airplane-mode enable; svc wifi disable; svc data disable", check=False)
            time.sleep(40)
            play.picture("v2-no-network")
            shell("cmd connectivity airplane-mode disable; svc wifi enable; svc data enable", check=False)
            play.until("coming back after the network was away", lambda: said("joined") > 1, 180)
            before = said("joined")
            shell("input keyevent HOME")
            time.sleep(45)
            shell(f"am start -W -n {APP}/.Game")
            play.until("coming back from elsewhere", lambda: said("joined") > before or play.state()[0] & WORLD and said("left") < before, 180)
            time.sleep(8)
            play.picture("v3-visit-again")
        finally:
            server.terminate()

    def open_house():
        """A world on the phone that others can visit."""
        play.start("FORGER_ARGS=--showcase --host")
        play.until("the open world", lambda: (play.state() or [0])[0] & WORLD, 300)
        time.sleep(5)
        adb("forward", "tcp:25799", "tcp:25733")
        with socket.create_connection(("127.0.0.1", 25799), 10) as line:
            line.settimeout(3)
            try:
                if line.recv(1) == b"":
                    raise RuntimeError("nobody listens on the phone")
            except socket.timeout:
                pass  # It waits for the greeting of the visitor.

    def finest():
        play.start("FORGER_ARGS=--showcase --hour=14", "FORGER_FINEST=yes", "FORGER_RELIEF=on")
        play.until("the finest pictures", lambda: (play.state() or [0])[0] & WORLD, 600)
        time.sleep(90)
        play.picture("17-finest")
        bad = [line for line in play.log().splitlines() if "shader" in line.lower() and ("error" in line.lower() or "fail" in line.lower())]
        if bad:
            raise RuntimeError("; ".join(bad)[:900])

    def update():
        # Over mobile data, so it has to ask before it loads.
        shell("svc wifi disable; svc data enable", check=False)
        play.start(updates)
        play.ready()
        if not old:
            play.press("Load now", "11-mobile-data", 90)
        play.until("the download", lambda: "is ready for the next start" in play.log(), 300)
        play.press("Install now", "12-install", 60)
        play.press("Open settings", "13-permission", 60)
        time.sleep(4)
        play.picture("13-settings")
        shell(f"appops set {APP} REQUEST_INSTALL_PACKAGES allow")
        shell("input keyevent BACK")
        play.until("the question", lambda: "packageinstaller" in shell("dumpsys activity activities | grep -i resumed", check=False).lower(), 90)
        play.press("(?:Update|Install)", "14-question", 60)
        play.until("version 0.0.2", lambda: "versionName=0.0.2" in shell(f"dumpsys package {APP}"), 180)
        play.start()
        play.ready()
        play.picture("15-updated")
        if not shell(f"run-as {APP} grep -rl Emulator files/.forger", check=False).strip():
            raise RuntimeError("the world did not survive the update")

    def light():
        """The same places as on a computer, in the same light."""
        bad = []
        for name, args in SCENES.items():
            home = f"/data/user/0/{APP}/files"
            orders = f"{SECONDS}000 picture {home}/{name}.png\n"
            adb("shell", f"run-as {APP} sh -c 'mkdir -p files; cat > files/orders; rm -f files/{name}.png'", data=orders.encode())
            play.start(f"FORGER_ARGS={args}", f"FORGER_SCRIPT={home}/orders", "FORGER_ALL=1", "FORGER_TELL=1")
            play.until(f"the picture of {name}", lambda: f"saved {home}/{name}.png" in play.log(), SECONDS + 240)
            time.sleep(2)
            picture = subprocess.run([ADB, "exec-out", f"run-as {APP} cat files/{name}.png"], stdout=subprocess.PIPE, timeout=120).stdout
            (out / f"light-{name}-android.png").write_bytes(picture)
            wide, high = struct.unpack(">II", picture[16:24])
            home = pathlib.Path("computer-home").resolve()
            shutil.rmtree(home, ignore_errors=True)
            home.mkdir()
            computer = (out / f"light-{name}-computer.png").resolve()
            (home / "orders").write_text(f"{SECONDS}000 picture {computer}\n{SECONDS + 3}000 quit\n")
            env = dict(os.environ, HOME=str(home), FORGER_SCRIPT=str(home / "orders"), FORGER_SIZE=f"{wide}x{high}", FORGER_DATA=str((packages / "data").resolve()))
            program = (packages / "forger").resolve()
            program.chmod(0o755)
            with (out / f"light-{name}-computer.log").open("w") as file:
                subprocess.run(["xvfb-run", "-a", "-s", f"-screen 0 {wide}x{high}x24", program, *args.split()], env=env, stdout=file, stderr=subprocess.STDOUT, timeout=600)
            done = subprocess.run([sys.executable, pathlib.Path(__file__).with_name("same_light.py"), computer, out / f"light-{name}-android.png"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            print(f"        {name}: {done.stdout.strip()}", flush=True)
            if done.returncode:
                bad.append(name)
        if bad:
            raise RuntimeError(f"other light than on a computer: {', '.join(bad)}")

    for work in [install, light, title, world, walk, away, killed, turned, water, visit, open_house, finest, update]:
        if os.environ.get("STEPS") and work.__name__ not in os.environ["STEPS"].split():
            continue
        play.step(work.__name__, work)
    (out / "forger.log").write_text(play.log())
    (out / "logcat.txt").write_text(adb("logcat", "-d", "-v", "time", check=False))
    (out / "now.png").unlink(missing_ok=True)
    if play.failed:
        sys.exit(f"failed: {', '.join(play.failed)}")


if __name__ == "__main__":
    main()
