#!/usr/bin/env python3
"""Types and moves the mouse like a person, through the X server of $DISPLAY.

Reads the same lines as FORGER_SCRIPT for: move, click, press, release, key,
down, up, type, turn. Only for invisible screens of tests. Unlike
FORGER_SCRIPT this also tests how the window gets its input.
"""
import ctypes
import sys
import time

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XStringToKeysym.restype = ctypes.c_ulong
NAMES = {"Enter": "Return", "Space": "space", "ArrowUp": "Up", "ArrowDown": "Down", "ArrowLeft": "Left", "ArrowRight": "Right", "Backspace": "BackSpace", " ": "space"}


def window(display):
    """The window of the game. Without a window manager nobody else gives it the focus."""
    root = ctypes.c_ulong(x11.XDefaultRootWindow(display))
    a, b, n = ctypes.c_ulong(), ctypes.c_ulong(), ctypes.c_uint()
    children = ctypes.POINTER(ctypes.c_ulong)()
    x11.XQueryTree(display, root, ctypes.byref(a), ctypes.byref(b), ctypes.byref(children), ctypes.byref(n))
    best = None
    for child in children[: n.value]:
        x, y, w, h, border, depth = ctypes.c_int(), ctypes.c_int(), ctypes.c_uint(), ctypes.c_uint(), ctypes.c_uint(), ctypes.c_uint()
        x11.XGetGeometry(display, ctypes.c_ulong(child), ctypes.byref(a), ctypes.byref(x), ctypes.byref(y), ctypes.byref(w), ctypes.byref(h), ctypes.byref(border), ctypes.byref(depth))
        if w.value > 400:
            best = child, x.value, y.value
    return best


def main():
    display = ctypes.c_void_p(x11.XOpenDisplay(None))
    begin = time.monotonic()

    def key(name, down):
        code = x11.XKeysymToKeycode(display, ctypes.c_ulong(x11.XStringToKeysym(NAMES.get(name, name).encode())))
        xtst.XTestFakeKeyEvent(display, code, down, 0)
        x11.XFlush(display)

    def button(number, down):
        xtst.XTestFakeButtonEvent(display, {1: 1, 2: 3, 3: 2}[number], down, 0)
        x11.XFlush(display)

    for line in open(sys.argv[1]):
        at, deed, *rest = line.split()
        time.sleep(max(0, int(at) / 1000 - (time.monotonic() - begin)))
        found = window(display)
        if not found:
            continue
        child, left, top = found
        x11.XSetInputFocus(display, ctypes.c_ulong(child), 1, 0)
        if deed == "move":
            xtst.XTestFakeMotionEvent(display, -1, left + int(rest[0]), top + int(rest[1]), 0)
            x11.XFlush(display)
        elif deed == "turn":
            for _ in range(10):
                xtst.XTestFakeRelativeMotionEvent(display, int(rest[0]) // 10, int(rest[1]) // 10, 0)
                x11.XFlush(display)
                time.sleep(0.02)
        elif deed in ("click", "press", "release"):
            number = int(rest[0]) if rest else 1
            if deed != "release":
                button(number, 1)
            if deed == "click":
                time.sleep(0.12)
            if deed != "press":
                button(number, 0)
        elif deed in ("key", "down", "up", "type"):
            for name in (" ".join(rest) if deed == "type" else rest):
                if deed != "up":
                    key(name, 1)
                if deed != "down":
                    time.sleep(0.08)
                    key(name, 0)


if __name__ == "__main__":
    main()
