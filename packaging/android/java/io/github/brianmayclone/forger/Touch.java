package io.github.brianmayclone.forger;

import static io.github.brianmayclone.forger.Native.*;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Handler;
import android.os.Looper;
import android.util.SparseArray;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ImageView;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.function.IntPredicate;

/**
 * Playing with fingers: a stick, buttons and swipes over the picture. The game
 * gets the same keys and buttons as from a keyboard and a mouse. It does what
 * web/touch.js does in browsers, with the same measures.
 */
final class Touch extends ViewGroup {
    /** A finger that moves less, in points of Android, stays in its place. */
    private static final float STILL = 10;
    /** Milliseconds until a resting finger digs. */
    private static final int REST = 280;
    /** Points per step in a list. */
    private static final float ROW = 40;
    /** How far the stick goes, and from where on it means running. */
    private static final float REACH = 46, RUN = 74;
    private static final int TOP = 0, EXTRA = 1, HAND = 2;

    private static final class Finger {
        float x, y, fromX, fromY, restX, restY, row;
        boolean stick, looks, moved, digs;
        Runnable timer;
    }

    private final class Button extends ImageView {
        final int place, order;
        final IntPredicate shown;
        boolean on;

        Button(int place, int order, int icon, int name, IntPredicate shown, Runnable down, Runnable up) {
            super(Touch.this.getContext());
            this.place = place;
            this.order = order;
            this.shown = shown;
            setImageResource(icon);
            setScaleType(ScaleType.CENTER);
            setContentDescription(getContext().getString(name));
            setVisibility(GONE);
            setOnTouchListener((v, e) -> {
                int action = e.getActionMasked();
                if (action == MotionEvent.ACTION_DOWN) {
                    setPressed(true);
                    if (down != null) down.run();
                } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                    setPressed(false);
                    if (up != null && (action == MotionEvent.ACTION_UP || down != null)) up.run();
                }
                invalidate();
                return true;
            });
        }

        @Override
        protected void onDraw(Canvas canvas) {
            boolean lit = on || isPressed();
            float round = place == HAND ? getWidth() / 2f : dp(14);
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(lit ? 0xCCF0A03C : 0x8014181C);
            canvas.drawRoundRect(1, 1, getWidth() - 1, getHeight() - 1, round, round, paint);
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(dp(1));
            paint.setColor(0x33FFFFFF);
            canvas.drawRoundRect(1, 1, getWidth() - 1, getHeight() - 1, round, round, paint);
            setColorFilter(lit ? 0xFF14110F : 0xFFFFFFFF);
            super.onDraw(canvas);
        }
    }

    private final Handler later = new Handler(Looper.getMainLooper());
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final List<Button> buttons = new ArrayList<>();
    private final SparseArray<Finger> fingers = new SparseArray<>();
    private final Set<Integer> held = new HashSet<>();
    private final Writing writing;
    private final float density;
    private final Button sneak;
    private int state;
    private float point = 1;
    private boolean open, runs, shown = true;
    /** Where the stick rests or the thumb has put it, and its knob. */
    private float stickX, stickY, knobX, knobY;
    private boolean near;

    Touch(Context context, View picture) {
        super(context);
        setWillNotDraw(false);
        density = getResources().getDisplayMetrics().density;
        writing = new Writing(context, picture);
        addView(writing, new LayoutParams(1, 1));

        IntPredicate always = Native::playing;
        add(TOP, 0, R.drawable.write, R.string.write, s -> (s & WRITES) != 0, null, writing::chosen);
        add(TOP, 1, R.drawable.close, R.string.close, s -> (s & WORLD) != 0 && (s & (BAG | READS)) != 0, null, this::shut);
        add(TOP, 2, R.drawable.bag, R.string.bag, always, () -> Native.key('e'), null);
        add(TOP, 3, R.drawable.more, R.string.more, always, () -> fold(!open), null);
        // On release, or the same finger would touch the menu below.
        add(TOP, 4, R.drawable.menu, R.string.menu, always, null, () -> Native.key(ESCAPE));
        extra(0, R.drawable.map, R.string.map, s -> true, 'm');
        extra(1, R.drawable.diary, R.string.diary, s -> (s & DIARY) != 0, 'j');
        extra(2, R.drawable.helper, R.string.helper, s -> (s & ENGINE) == 0, 'h');
        extra(3, R.drawable.toss, R.string.toss, s -> true, 'q');
        extra(4, R.drawable.talk, R.string.talk, s -> (s & ONLINE) != 0, 't');
        extra(5, R.drawable.fly, R.string.fly, s -> (s & MAY_FLY) != 0, 'g');
        add(HAND, 0, R.drawable.jump, R.string.jump, always, () -> hold(SPACE, true), () -> hold(SPACE, false));
        // Stays down until the next touch, so that the thumb is free.
        sneak = add(HAND, 1, R.drawable.sneak, R.string.sneak, always, () -> hold('c', !held.contains((int) 'c')), null);
        add(HAND, 2, R.drawable.use, R.string.use, always, () -> Native.event(PRESS, 2), () -> Native.event(RELEASE, 2));
        add(HAND, 3, R.drawable.strike, R.string.strike, always, () -> Native.event(PRESS, 1), () -> Native.event(RELEASE, 1));
        add(HAND, 4, R.drawable.whistle, R.string.whistle, s -> Native.playing(s) && (s & ENGINE) != 0, () -> Native.key('h'), null);
        add(HAND, 5, R.drawable.uncouple, R.string.uncouple, s -> Native.playing(s) && (s & ENGINE) != 0, () -> Native.key('x'), null);
        add(HAND, 6, R.drawable.view, R.string.view, s -> Native.playing(s) && (s & SEAT) != 0, () -> Native.key('v'), null);
    }

    private Button add(int place, int order, int icon, int name, IntPredicate shown, Runnable down, Runnable up) {
        Button button = new Button(place, order, icon, name, shown, down, up);
        buttons.add(button);
        addView(button);
        return button;
    }

    private void extra(int order, int icon, int name, IntPredicate shown, char key) {
        add(EXTRA, order, icon, name, s -> Native.playing(s) && shown.test(s), () -> {
            fold(false);
            Native.key(key);
        }, null);
    }

    private float dp(float n) {
        return n * density;
    }

    /** Points of Android or of the game, whatever is larger: buttons keep clear of what the game draws. */
    private float clear(float n, float game) {
        return Math.max(dp(n), game * point);
    }

    @Override
    protected void onLayout(boolean changed, int l, int t, int r, int b) {
        float w = r - l, h = b - t, edge = dp(12);
        boolean drives = (state & ENGINE) != 0, packs = (state & BAG) != 0, narrow = w < dp(500);
        float left = drives && !narrow ? clear(256, 256) : edge, top = drives && narrow ? dp(200) : edge;
        float x = left, side = dp(46);
        writing.layout(0, 0, 1, 1);
        for (int i = 0; i < getChildCount(); i++) {
            // The pointer of a gamepad moves by itself.
            View child = getChildAt(i);
            if (!(child instanceof Button) && child != writing) child.layout(0, 0, child.getLayoutParams().width, child.getLayoutParams().height);
        }
        if (packs) {
            // The supplies have their tabs on the left.
            x = w - edge - side * count(TOP) - edge * (count(TOP) - 1);
        }
        for (Button button : buttons) {
            if (button.getVisibility() != VISIBLE || button.place != TOP) continue;
            put(button, x, top, side);
            x += side + edge;
        }
        x = left;
        for (Button button : buttons) {
            if (button.getVisibility() != VISIBLE || button.place != EXTRA) continue;
            put(button, x, top + dp(58), dp(52));
            x += dp(52) + edge;
        }
        // From the right, and upwards once a row is full.
        int columns = h < dp(500) || w > dp(700) ? 4 : 3, at = 0;
        float round = dp(58), foot = h - (h < dp(500) ? clear(142, 142) : clear(158, 152));
        int rows = (count(HAND) + columns - 1) / Math.max(columns, 1);
        for (Button button : buttons) {
            if (button.getVisibility() != VISIBLE || button.place != HAND) continue;
            float across = w - edge - round - (at % columns) * (round + edge);
            put(button, across, foot - round - (rows - 1 - at / columns) * (round + edge), round);
            at++;
        }
        if (!near) rest();
    }

    private int count(int place) {
        int n = 0;
        for (Button button : buttons) if (button.place == place && button.getVisibility() == VISIBLE) n++;
        return n;
    }

    private void put(View view, float x, float y, float side) {
        view.measure(MeasureSpec.makeMeasureSpec(Math.round(side), MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(Math.round(side), MeasureSpec.EXACTLY));
        view.layout(Math.round(x), Math.round(y), Math.round(x + side), Math.round(y + side));
    }

    private void rest() {
        stickX = dp(84);
        stickY = getHeight() - clear(148, 150);
        knobX = knobY = 0;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        if (!shown || !Native.playing(state)) return;
        int alpha = near ? 255 : 178;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0x14181C);
        paint.setAlpha(0x4D * alpha / 255);
        canvas.drawCircle(stickX, stickY, dp(58), paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(dp(2));
        paint.setColor(runs ? 0xF0A03C : 0xFFFFFF);
        paint.setAlpha(runs ? 255 : 0x44 * alpha / 255);
        canvas.drawCircle(stickX, stickY, dp(57), paint);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xFFFFFF);
        paint.setAlpha(0xCC * alpha / 255);
        canvas.drawCircle(stickX + knobX, stickY + knobY, dp(25), paint);
    }

    /** Somebody plays with a keyboard, a mouse or a gamepad, or with fingers again. */
    void show(boolean on) {
        if (shown == on) return;
        shown = on;
        if (!on) letGo();
        Native.event(FINGERS, on ? 1 : 0);
        refresh();
    }

    boolean shown() {
        return shown;
    }

    private void refresh() {
        for (Button button : buttons) {
            boolean there = shown && button.shown.test(state) && (button.place != EXTRA || open);
            button.setVisibility(there ? VISIBLE : GONE);
        }
        requestLayout();
        invalidate();
    }

    /** The game is somewhere else now. */
    void situation(int now, int[] fields, float point) {
        int old = state;
        state = now;
        this.point = point;
        writing.fields(fields, point);
        if (!Native.playing(now)) open = false;
        refresh();
        // The world wants a click before it takes the mouse for looking around.
        if ((now & WORLD) != 0 && (now & (BAG | WRITES | CAPTURED)) == 0) {
            letGo();
            Native.click(1);
        }
        if ((old & WRITES) != 0 && (now & WRITES) == 0) writing.stop();
    }

    void keyboard(int height) {
        writing.keyboard(height);
    }

    boolean writes() {
        return writing.active();
    }

    void back() {
        if (writing.active()) writing.stop();
        else if ((state & WORLD) != 0 && (state & (BAG | READS)) != 0) shut();
        else Native.key(ESCAPE);
    }

    private void shut() {
        writing.stop();
        Native.key((state & BAG) != 0 && (state & WRITES) == 0 ? 'e' : ESCAPE);
    }

    private void fold(boolean open) {
        if (this.open == open) return;
        this.open = open;
        refresh();
    }

    private void hold(int key, boolean on) {
        if (on ? !held.add(key) : !held.remove(key)) return;
        Native.hold(key, on);
        sneak.on = held.contains((int) 'c');
        sneak.invalidate();
    }

    void letGo() {
        for (int key : new ArrayList<>(held)) hold(key, false);
        for (int i = 0; i < fingers.size(); i++) {
            Finger f = fingers.valueAt(i);
            if (f.timer != null) later.removeCallbacks(f.timer);
            if (f.digs) Native.event(RELEASE, 1);
        }
        fingers.clear();
        lean(false, 0, 0);
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        int i = e.getActionIndex(), id = e.getPointerId(i);
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN:
                show(true);
                begin(id, e.getX(i), e.getY(i));
                break;
            case MotionEvent.ACTION_MOVE:
                for (int k = 0; k < e.getPointerCount(); k++) move(fingers.get(e.getPointerId(k)), e.getX(k), e.getY(k));
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP:
                end(id, false);
                break;
            case MotionEvent.ACTION_CANCEL:
                while (fingers.size() > 0) end(fingers.keyAt(0), true);
                break;
            default:
                break;
        }
        return true;
    }

    private boolean steered() {
        for (int i = 0; i < fingers.size(); i++) if (fingers.valueAt(i).stick) return true;
        return false;
    }

    private void begin(int id, float x, float y) {
        fold(false);
        Finger f = new Finger();
        f.x = f.fromX = x;
        f.y = f.fromY = y;
        boolean free = Native.playing(state);
        if (free && !steered() && x < getWidth() * 0.42 && y > getHeight() * 0.35) f.stick = true;
        else if (free) f.looks = true;
        fingers.put(id, f);
        if (f.stick) {
            // The stick comes to the thumb, not the other way around.
            stickX = x;
            stickY = y;
            near = true;
            invalidate();
        } else if (f.looks) {
            f.timer = () -> {
                f.digs = true;
                performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                Native.event(PRESS, 1);
            };
            later.postDelayed(f.timer, REST);
        } else {
            Native.event(PLACE, at(x), at(y), 0);
        }
    }

    /** Points of the picture. */
    private int at(float pixels) {
        return (int) (pixels / point);
    }

    private void move(Finger f, float x, float y) {
        if (f == null) return;
        float dx = (x - f.x) / density, dy = (y - f.y) / density;
        if (!f.moved && Math.hypot(x - f.fromX, y - f.fromY) > dp(STILL)) {
            f.moved = true;
            if (!f.digs && f.timer != null) later.removeCallbacks(f.timer);
        }
        if (f.stick) {
            lean(true, (x - f.fromX) / density, (y - f.fromY) / density);
            return;
        }
        if (!f.moved && !f.digs) return;
        f.x = x;
        f.y = y;
        if (f.looks) {
            f.restX += dx * 1.2f;
            f.restY += dy * 1.2f;
            int wayX = (int) f.restX, wayY = (int) f.restY;
            f.restX -= wayX;
            f.restY -= wayY;
            if (wayX != 0 || wayY != 0) Native.event(WAY, wayX, wayY, 0);
            return;
        }
        f.row += dy;
        int rows = (int) (f.row / ROW);
        f.row -= rows * ROW;
        if (rows != 0 && (state & BAG) != 0) Native.event(SCROLL, -rows);
        else for (int i = 0; i < Math.abs(rows); i++) Native.event(WHEEL, Integer.signum(rows));
    }

    private void end(int id, boolean lost) {
        Finger f = fingers.get(id);
        if (f == null) return;
        fingers.remove(id);
        if (f.timer != null) later.removeCallbacks(f.timer);
        int x = at(f.x), y = at(f.y);
        if (f.stick) {
            lean(false, 0, 0);
            // The bar below reaches under the stick.
            if (!f.moved && !lost) Native.event(TAP, x, y, 0);
            return;
        }
        if (f.digs) {
            Native.event(RELEASE, 1);
            return;
        }
        if (f.moved || lost) return;
        // In the world the game first looks whether something lies there.
        int button = f.looks || (state & TALKS) != 0 ? 2 : (state & READS) != 0 ? 0 : 1;
        writing.touched(x, y);
        // A chat line is already accepting text. A click behind it uses a tool.
        if ((state & WORLD) != 0 && (state & WRITES) != 0 && (state & BAG) == 0) return;
        Native.event(PLACE, x, y, 0);
        Native.event(TAP, x, y, button);
    }

    /** Where the stick stands, from its middle, as the four keys for walking. */
    private void lean(boolean on, float x, float y) {
        float far = (float) Math.hypot(x, y);
        float ax = far > 12 ? x / far : 0, ay = far > 12 ? y / far : 0;
        boolean fast = far > RUN && ay < -0.7;
        if (fast && !runs) {
            // Twice in a row means running.
            hold('w', false);
            Native.key('w');
            Native.key('w');
        } else if (!fast && runs && far < RUN * 0.8) {
            hold('w', false);
            runs = false;
        }
        runs |= fast;
        if (!on) runs = false;
        hold('w', ay < -0.38);
        hold('s', ay > 0.38);
        hold('a', ax < -0.38);
        hold('d', ax > 0.38);
        float k = far > 0 ? Math.min(far, REACH) / far : 0;
        knobX = dp(x * k);
        knobY = dp(y * k);
        if (!on) {
            near = false;
            rest();
        }
        invalidate();
    }
}
