package io.github.brianmayclone.forger;

/** The game, see crates/platform/src/android/java.rs. */
final class Native {
    // The numbers of `event`, as in web/events.js.
    static final int KEY_UP = 0, KEY_DOWN = 1, RELEASE = 2, PRESS = 3, PLACE = 4, WAY = 5, WHEEL = 6, BLUR = 7, CLOSE = 9;
    /** A short touch with the button to press if nothing lies there, rows of the supplies, and whether fingers play. */
    static final int TAP = 20, SCROLL = 22, HEAT = 23, FINGERS = 30;
    // What is on the picture, as in apps/forger/src/touch/situation.rs.
    static final int WORLD = 1, BAG = 2, WRITES = 4, READS = 8, SEAT = 16, ENGINE = 32, MAY_FLY = 64, DIARY = 128, ONLINE = 256, CAPTURED = 512, TALKS = 1024, FILM = 8192;
    // As in crates/platform/src/input.rs.
    static final int ENTER = 0x100, BACKSPACE = 0x101, TAB = 0x102, ESCAPE = 0x103, SPACE = 0x104, UP = 0x105, DOWN = 0x106, LEFT = 0x107, RIGHT = 0x108;

    static {
        System.loadLibrary("forger_game");
    }

    private Native() {}

    static native void start(Game game, String apk, String variables);

    /** Null gives the surface back, and returns when nobody draws on it. */
    static native void surface(android.view.Surface surface);

    static native void size(int width, int height, float density, float hertz);

    static native void event(int kind, int a, int b, int c);

    /** Returns when the world is saved. */
    static native void pause();

    static native void resume();

    /** Not zero on the first page. */
    static native int home();

    static native void progress(long bytes, long total);

    static native void refused();

    static void event(int kind, int a) {
        event(kind, a, 0, 0);
    }

    /** Presses a key and lets it go. Letters have their own number. */
    static void key(int key) {
        hold(key, true);
        hold(key, false);
    }

    static void hold(int key, boolean down) {
        int letter = key == SPACE ? ' ' : key < 0x100 ? key : 0;
        event(down ? KEY_DOWN : KEY_UP, key, letter, 0);
    }

    static void click(int button) {
        event(PRESS, button);
        event(RELEASE, button);
    }

    static boolean playing(int state) {
        return (state & WORLD) != 0 && (state & (BAG | WRITES | READS)) == 0;
    }
}
