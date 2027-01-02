package io.github.brianmayclone.forger;

import static io.github.brianmayclone.forger.Native.*;

import android.content.Context;
import android.graphics.Color;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * Brings the keyboard of the phone for the text fields of the game. The game
 * keeps its text for itself: here is a space for each of its characters, so
 * that deleting works, and what is written goes there as keys.
 */
final class Writing extends EditText implements TextWatcher {
    private final View picture;
    private List<int[]> fields = new ArrayList<>();
    private int[] field;
    private float point = 1;
    private String known = "";
    private final List<Integer> widths = new ArrayList<>();
    private int limit = Integer.MAX_VALUE, height;
    private boolean own;

    Writing(Context context, View picture) {
        super(context);
        this.picture = picture;
        setBackgroundColor(Color.TRANSPARENT);
        setTextColor(Color.TRANSPARENT);
        setCursorVisible(false);
        setPadding(0, 0, 0, 0);
        setFocusable(false);
        setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO);
        setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN);
        setOnEditorActionListener((v, action, event) -> {
            Native.key(ENTER);
            stop();
            return true;
        });
        addTextChangedListener(this);
    }

    boolean active() {
        return field != null && isFocused();
    }

    /** Each field: how many numbers, its place, whether it is chosen, its limit and the bytes of its characters. */
    void fields(int[] all, float point) {
        this.point = point;
        fields = new ArrayList<>();
        for (int i = 0; i < all.length; i += all[i] + 1) fields.add(java.util.Arrays.copyOfRange(all, i + 1, i + 1 + all[i]));
        if (field == null) return;
        field = find();
        if (field == null) stop();
        else reveal();
    }

    private int[] find() {
        for (int[] f : fields) if (f[4] != 0) return f;
        return null;
    }

    void chosen() {
        int[] f = find();
        if (f != null) write(f);
    }

    /** A finger touched the picture there. */
    void touched(int x, int y) {
        for (int[] f : fields) {
            if (x >= f[0] && x < f[0] + f[2] && y >= f[1] && y < f[1] + f[3]) {
                write(f);
                return;
            }
        }
        stop();
    }

    private void write(int[] f) {
        widths.clear();
        limit = f[5] > 0 ? f[5] : Integer.MAX_VALUE;
        if (f[5] > 0) for (int i = 6; i < f.length; i++) widths.add(f[i]);
        else for (int i = 0; i < 40; i++) widths.add(1);
        field = f;
        StringBuilder spaces = new StringBuilder();
        for (int i = 0; i < widths.size(); i++) spaces.append(' ');
        set(spaces.toString());
        setFocusable(true);
        setFocusableInTouchMode(true);
        requestFocus();
        input().restartInput(this);
        input().showSoftInput(this, 0);
        reveal();
    }

    private void set(String text) {
        own = true;
        known = text;
        setText(text);
        setSelection(text.length());
        own = false;
    }

    private InputMethodManager input() {
        return (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
    }

    void stop() {
        field = null;
        if (isFocused()) {
            input().hideSoftInputFromWindow(getWindowToken(), 0);
            clearFocus();
        }
        setFocusable(false);
        picture.setTranslationY(0);
    }

    void keyboard(int height) {
        boolean closed = this.height > 0 && height == 0;
        this.height = height;
        if (closed && field != null) stop();
        else reveal();
    }

    /** Lifts the picture until the keyboard does not hide the field. */
    private void reveal() {
        if (field == null) return;
        float gap = 12 * getResources().getDisplayMetrics().density;
        float top = field[1] * point, bottom = (field[1] + field[3]) * point, free = picture.getHeight() - height;
        picture.setTranslationY(Math.max(gap - top, Math.min(0, free - bottom - gap)));
    }

    @Override
    public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

    @Override
    public void onTextChanged(CharSequence s, int start, int before, int count) {}

    /** What was written since the last time, as keys. Keyboards change whole words. */
    @Override
    public void afterTextChanged(Editable text) {
        if (own || widths == null || field == null) return;
        int[] old = known.codePoints().toArray(), now = text.toString().codePoints().toArray();
        int same = 0;
        while (same < old.length && same < now.length && old[same] == now[same]) same++;
        for (int i = same; i < old.length; i++) Native.key(BACKSPACE);
        while (widths.size() > same) widths.remove(widths.size() - 1);
        int used = 0;
        for (int n : widths) used += n;
        StringBuilder accepted = new StringBuilder(new String(now, 0, same));
        for (int i = same; i < now.length; i++) {
            String c = new String(Character.toChars(now[i]));
            int size = c.getBytes(StandardCharsets.UTF_8).length;
            // As the game counts, or a later Backspace would take too much.
            if (used + size > limit || Character.isISOControl(now[i])) continue;
            used += size;
            widths.add(size);
            accepted.append(c);
            // A printed character is not a key code. U+0100 would mean Enter.
            Native.event(KEY_DOWN, 0, now[i], 0);
            Native.event(KEY_UP, 0, now[i], 0);
        }
        known = accepted.toString();
        if (!known.contentEquals(text)) set(known);
    }
}
