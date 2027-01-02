package io.github.brianmayclone.forger;

import static io.github.brianmayclone.forger.Native.*;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.Choreographer;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import java.util.HashSet;
import java.util.Set;

/** Keyboard, mouse and gamepad, for tablets on a desk and phones on a television. */
final class Hands implements Choreographer.FrameCallback {
    /** How far a stick of a gamepad moves before it counts. */
    private static final float DEAD = 0.2f;
    /** Points of the view and of the pointer per second with the stick at its end. */
    private static final float TURN = 900, GLIDE = 520;

    private final View picture;
    private final Touch touch;
    private final Pointer pointer;
    private final Set<Integer> held = new HashSet<>();
    private final Set<Integer> pressed = new HashSet<>();
    private int state;
    private float point = 1, lx, ly, rx, ry, x = -1, y, restX, restY, wheel;
    private boolean captured, mouse, ticks, runs;
    private long last;

    /** Shows where a gamepad points to in menus. */
    private static final class Pointer extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        Pointer(Context context) {
            super(context);
            setVisibility(GONE);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float r = getWidth() / 2f;
            paint.setColor(0xFF14110F);
            canvas.drawCircle(r, r, r, paint);
            paint.setColor(0xFFF0A03C);
            canvas.drawCircle(r, r, r * 0.75f, paint);
        }
    }

    Hands(Context context, View picture, Touch touch) {
        this.picture = picture;
        this.touch = touch;
        pointer = new Pointer(context);
        int side = Math.round(16 * context.getResources().getDisplayMetrics().density);
        touch.addView(pointer, new ViewGroup.LayoutParams(side, side));
        pointer.layout(0, 0, side, side);
        // A mouse comes here before the fingers see it.
        touch.setOnTouchListener((v, e) -> e.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE && mouse(e, e.getX(), e.getY()));
        picture.setFocusable(true);
        picture.setFocusableInTouchMode(true);
        picture.setDefaultFocusHighlightEnabled(false);
        picture.setOnCapturedPointerListener((v, e) -> {
            float dx = 0, dy = 0;
            for (int i = 0; i < e.getHistorySize(); i++) {
                dx += e.getHistoricalX(i);
                dy += e.getHistoricalY(i);
            }
            way(dx + e.getX(), dy + e.getY());
            return mouse(e, -1, -1);
        });
    }

    void situation(int now, float point) {
        boolean played = Native.playing(state);
        state = now;
        this.point = point;
        if (played != Native.playing(now)) letGo();
        place();
    }

    void capture(boolean on) {
        captured = on;
        hold();
        place();
    }

    void focused(boolean on) {
        if (on) hold();
    }

    private void hold() {
        if (captured && mouse) {
            picture.requestFocus();
            picture.requestPointerCapture();
        } else if (picture.hasPointerCapture()) {
            picture.releasePointerCapture();
        }
    }

    void letGo() {
        for (int key : new HashSet<>(held)) key(key, false);
        for (int button : new HashSet<>(pressed)) press(button, false);
        runs = false;
    }

    private void key(int key, boolean down) {
        if (down ? held.add(key) : held.remove(key)) Native.hold(key, down);
    }

    private void press(int button, boolean down) {
        if (down ? pressed.add(button) : pressed.remove(button)) Native.event(down ? PRESS : RELEASE, button);
    }

    private void way(float dx, float dy) {
        restX += dx;
        restY += dy;
        int wayX = (int) restX, wayY = (int) restY;
        restX -= wayX;
        restY -= wayY;
        if (wayX != 0 || wayY != 0) Native.event(WAY, wayX, wayY, 0);
    }

    // Keyboard.

    boolean key(KeyEvent e) {
        int code = e.getKeyCode();
        if (code == KeyEvent.KEYCODE_BACK && !e.isFromSource(InputDevice.SOURCE_GAMEPAD) || e.isSystem() && code != KeyEvent.KEYCODE_BACK) return false;
        if (KeyEvent.isGamepadButton(code) || code == KeyEvent.KEYCODE_BACK || e.isFromSource(InputDevice.SOURCE_GAMEPAD) && code >= KeyEvent.KEYCODE_DPAD_UP && code <= KeyEvent.KEYCODE_DPAD_CENTER) return pad(e);
        // What the keyboard on the screen sends belongs to the field.
        if (touch.writes() && (e.getFlags() & KeyEvent.FLAG_SOFT_KEYBOARD) != 0) return false;
        if (e.getAction() == KeyEvent.ACTION_MULTIPLE) return false;
        int key = named(code), letter = e.getUnicodeChar() & 0x7FFFFFFF;
        if (e.isCtrlPressed() && !e.isAltPressed() && letter == 0) letter = e.getUnicodeChar(e.getMetaState() & ~KeyEvent.META_CTRL_MASK);
        if (key == 0 && letter == 0) return false;
        if (key == 0) key = letter;
        if (key >= 0x100 && key != SPACE) letter = 0;
        boolean altgr = (e.getMetaState() & KeyEvent.META_ALT_RIGHT_ON) != 0;
        int together = (e.isShiftPressed() ? 1 : 0) | (e.isCtrlPressed() ? 2 : 0) | (e.isAltPressed() ? 4 : 0) | (altgr ? 16 : 0);
        touch.show(false);
        Native.event(e.getAction() == KeyEvent.ACTION_DOWN ? KEY_DOWN : KEY_UP, key, letter, together);
        return true;
    }

    private static int named(int code) {
        switch (code) {
            case KeyEvent.KEYCODE_ENTER:
            case KeyEvent.KEYCODE_NUMPAD_ENTER: return ENTER;
            case KeyEvent.KEYCODE_DEL: return BACKSPACE;
            case KeyEvent.KEYCODE_TAB: return TAB;
            case KeyEvent.KEYCODE_ESCAPE: return ESCAPE;
            case KeyEvent.KEYCODE_SPACE: return SPACE;
            case KeyEvent.KEYCODE_DPAD_UP: return UP;
            case KeyEvent.KEYCODE_DPAD_DOWN: return DOWN;
            case KeyEvent.KEYCODE_DPAD_LEFT: return LEFT;
            case KeyEvent.KEYCODE_DPAD_RIGHT: return RIGHT;
            case KeyEvent.KEYCODE_FORWARD_DEL: return 0x120;
            case KeyEvent.KEYCODE_MOVE_HOME: return 0x121;
            case KeyEvent.KEYCODE_MOVE_END: return 0x122;
            case KeyEvent.KEYCODE_PAGE_UP: return 0x123;
            case KeyEvent.KEYCODE_PAGE_DOWN: return 0x124;
            default: return code >= KeyEvent.KEYCODE_F1 && code <= KeyEvent.KEYCODE_F12 ? 0x140 + code - KeyEvent.KEYCODE_F1 : 0;
        }
    }

    // Mouse.

    private boolean mouse(MotionEvent e, float px, float py) {
        if (!mouse) {
            mouse = true;
            pointer.setVisibility(View.GONE);
            hold();
        }
        touch.show(false);
        if (px >= 0) Native.event(PLACE, (int) (px / point), (int) (py / point), 0);
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_BUTTON_PRESS:
            case MotionEvent.ACTION_BUTTON_RELEASE:
                int button = e.getActionButton() == MotionEvent.BUTTON_PRIMARY ? 1 : e.getActionButton() == MotionEvent.BUTTON_SECONDARY ? 2 : e.getActionButton() == MotionEvent.BUTTON_TERTIARY ? 3 : 0;
                if (button > 0) press(button, e.getActionMasked() == MotionEvent.ACTION_BUTTON_PRESS);
                break;
            case MotionEvent.ACTION_SCROLL:
                wheel += e.getAxisValue(MotionEvent.AXIS_VSCROLL);
                int steps = (int) wheel;
                wheel -= steps;
                if (steps != 0) Native.event(WHEEL, steps);
                break;
            default:
                break;
        }
        return true;
    }

    // Gamepad.

    boolean motion(MotionEvent e) {
        if (e.isFromSource(InputDevice.SOURCE_MOUSE)) {
            int[] at = new int[2];
            touch.getLocationInWindow(at);
            return mouse(e, e.getX() - at[0], e.getY() - at[1]);
        }
        if (!e.isFromSource(InputDevice.SOURCE_JOYSTICK)) return false;
        lx = e.getAxisValue(MotionEvent.AXIS_X);
        ly = e.getAxisValue(MotionEvent.AXIS_Y);
        rx = e.getAxisValue(MotionEvent.AXIS_Z);
        ry = e.getAxisValue(MotionEvent.AXIS_RZ);
        uses();
        if (Native.playing(state)) {
            press(1, Math.max(e.getAxisValue(MotionEvent.AXIS_RTRIGGER), e.getAxisValue(MotionEvent.AXIS_GAS)) > 0.4f);
            press(2, Math.max(e.getAxisValue(MotionEvent.AXIS_LTRIGGER), e.getAxisValue(MotionEvent.AXIS_BRAKE)) > 0.4f);
            walk();
        }
        hat((int) Math.signum(Math.round(e.getAxisValue(MotionEvent.AXIS_HAT_X))), (int) Math.signum(Math.round(e.getAxisValue(MotionEvent.AXIS_HAT_Y))));
        if (!ticks && (Math.hypot(rx, ry) > DEAD || Math.hypot(lx, ly) > DEAD)) {
            ticks = true;
            last = System.nanoTime();
            Choreographer.getInstance().postFrameCallback(this);
        }
        return true;
    }

    /** A gamepad is in somebody's hands. */
    private void uses() {
        if (Math.hypot(rx, ry) <= DEAD && Math.hypot(lx, ly) <= DEAD) return;
        mouse = false;
        touch.show(false);
        place();
    }

    private void walk() {
        boolean fast = ly < -0.95f;
        if (fast && !runs) {
            // Twice in a row means running.
            key('w', false);
            Native.key('w');
            Native.key('w');
        }
        runs = fast || runs && ly < -0.6f;
        key('w', ly < -0.38f);
        key('s', ly > 0.38f);
        key('a', lx < -0.38f);
        key('d', lx > 0.38f);
    }

    private int hatX, hatY;

    private void hat(int nowX, int nowY) {
        if (nowX != hatX && nowX != 0) cross(nowX > 0 ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT);
        if (nowY != hatY && nowY != 0) cross(nowY > 0 ? KeyEvent.KEYCODE_DPAD_DOWN : KeyEvent.KEYCODE_DPAD_UP);
        hatX = nowX;
        hatY = nowY;
    }

    private void cross(int code) {
        touch.show(false);
        boolean plays = Native.playing(state);
        switch (code) {
            case KeyEvent.KEYCODE_DPAD_LEFT: Native.event(WHEEL, 1); break;
            case KeyEvent.KEYCODE_DPAD_RIGHT: Native.event(WHEEL, -1); break;
            case KeyEvent.KEYCODE_DPAD_UP: if (plays) Native.key('m'); else Native.event(WHEEL, 1); break;
            default: if (plays) Native.key('h'); else Native.event(WHEEL, -1); break;
        }
    }

    private boolean pad(KeyEvent e) {
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN, plays = Native.playing(state);
        if (down && e.getRepeatCount() > 0) return true;
        mouse = false;
        touch.show(false);
        place();
        int code = e.getKeyCode();
        switch (code) {
            case KeyEvent.KEYCODE_BUTTON_A:
            case KeyEvent.KEYCODE_DPAD_CENTER:
                if (plays || held.contains(SPACE)) key(SPACE, down);
                else press(1, down);
                return true;
            case KeyEvent.KEYCODE_BUTTON_B:
            case KeyEvent.KEYCODE_BACK:
                if (plays && code != KeyEvent.KEYCODE_BACK || held.contains((int) 'c')) key('c', down);
                else if (down) touch.back();
                return true;
            case KeyEvent.KEYCODE_BUTTON_X: if (down && (state & WORLD) != 0) Native.key('e'); return true;
            case KeyEvent.KEYCODE_BUTTON_Y: if (down && plays) Native.key('q'); return true;
            case KeyEvent.KEYCODE_BUTTON_L1: if (down) Native.event(WHEEL, 1); return true;
            case KeyEvent.KEYCODE_BUTTON_R1: if (down) Native.event(WHEEL, -1); return true;
            case KeyEvent.KEYCODE_BUTTON_L2: press(2, down); return true;
            case KeyEvent.KEYCODE_BUTTON_R2: press(1, down); return true;
            case KeyEvent.KEYCODE_BUTTON_THUMBL: if (down && plays) Native.key('g'); return true;
            case KeyEvent.KEYCODE_BUTTON_THUMBR: if (down && plays) Native.key('v'); return true;
            case KeyEvent.KEYCODE_BUTTON_START: if (down) Native.key(ESCAPE); return true;
            case KeyEvent.KEYCODE_BUTTON_SELECT: if (down && plays) Native.key('j'); return true;
            default: if (down && code >= KeyEvent.KEYCODE_DPAD_UP && code <= KeyEvent.KEYCODE_DPAD_RIGHT) cross(code); return true;
        }
    }

    @Override
    public void doFrame(long now) {
        float seconds = Math.min((now - last) / 1e9f, 0.1f);
        last = Math.max(last, now);
        boolean turns = Math.hypot(rx, ry) > DEAD, glides = Math.hypot(lx, ly) > DEAD;
        if (Native.playing(state)) {
            // Small movements are fine ones.
            if (turns) way(rx * Math.abs(rx) * TURN * seconds, ry * Math.abs(ry) * TURN * seconds);
        } else if (glides && x >= 0) {
            x = Math.max(0, Math.min(picture.getWidth() - 1, x + lx * GLIDE * point * seconds));
            y = Math.max(0, Math.min(picture.getHeight() - 1, y + ly * GLIDE * point * seconds));
            place();
        }
        ticks = turns || glides;
        if (ticks) Choreographer.getInstance().postFrameCallback(this);
    }

    /** The pointer is only there for a gamepad in menus. */
    private void place() {
        boolean there = !touch.shown() && !mouse && !Native.playing(state) && InputDevices.pad();
        pointer.setVisibility(there ? View.VISIBLE : View.GONE);
        if (!there) return;
        if (x < 0) {
            x = picture.getWidth() / 2f;
            y = picture.getHeight() / 2f;
        }
        pointer.setTranslationX(x - pointer.getWidth() / 2f);
        pointer.setTranslationY(y - pointer.getHeight() / 2f);
        Native.event(PLACE, (int) (x / point), (int) (y / point), 0);
    }

    private static final class InputDevices {
        static boolean pad() {
            for (int id : InputDevice.getDeviceIds()) {
                InputDevice device = InputDevice.getDevice(id);
                if (device != null && device.supportsSource(InputDevice.SOURCE_GAMEPAD)) return true;
            }
            return false;
        }
    }
}
