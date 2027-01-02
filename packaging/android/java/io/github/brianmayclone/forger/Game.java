package io.github.brianmayclone.forger;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.os.PowerManager;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.FrameLayout;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Locale;

/** The only page of the app: the picture of the game with the controls above it. */
public final class Game extends Activity implements SurfaceHolder.Callback {
    private SurfaceView picture;
    private Touch touch;
    private Hands hands;
    private Updates updates;
    private WifiManager.MulticastLock air;
    private static boolean started;

    @Override
    @SuppressWarnings("deprecation")
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (started) {
            // The game lives once in a process and belongs to its first page.
            finish();
            again();
            return;
        }
        started = true;
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        FrameLayout root = new FrameLayout(this);
        picture = new SurfaceView(this);
        picture.getHolder().addCallback(this);
        root.addView(picture);
        touch = new Touch(this, picture);
        root.addView(touch);
        hands = new Hands(this, picture, touch);
        // Nothing of the game may lie under a camera.
        root.setOnApplyWindowInsetsListener((view, insets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets hole = insets.getInsets(WindowInsets.Type.displayCutout());
                view.setPadding(hole.left, hole.top, hole.right, hole.bottom);
                touch.keyboard(insets.isVisible(WindowInsets.Type.ime()) ? insets.getInsets(WindowInsets.Type.ime()).bottom : 0);
            } else if (Build.VERSION.SDK_INT >= 28 && insets.getDisplayCutout() != null) {
                android.view.DisplayCutout hole = insets.getDisplayCutout();
                view.setPadding(hole.getSafeInsetLeft(), hole.getSafeInsetTop(), hole.getSafeInsetRight(), hole.getSafeInsetBottom());
            }
            return insets;
        });
        // Older versions of Android show the bars after the keyboard was there.
        getWindow().getDecorView().setOnSystemUiVisibilityChangeListener(bars -> {
            if (Build.VERSION.SDK_INT < 30 && (bars & View.SYSTEM_UI_FLAG_FULLSCREEN) == 0) root.postDelayed(this::whole, 1500);
        });
        setContentView(root);
        updates = new Updates(this);
        whole();
        Native.start(this, getPackageCodePath(), variables());
        if (Build.VERSION.SDK_INT >= 29) {
            ((PowerManager) getSystemService(Context.POWER_SERVICE)).addThermalStatusListener(heat -> Native.event(Native.HEAT, heat));
        }
        // Android hides questions of others in the home network otherwise, and
        // nobody would find a world that is open here.
        air = ((WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE)).createMulticastLock("forger");
        air.setReferenceCounted(false);
    }

    private String variables() {
        StringBuilder all = new StringBuilder();
        all.append("HOME=").append(getFilesDir()).append('\n');
        all.append("TMPDIR=").append(getCacheDir()).append('\n');
        all.append("FORGER_LANG=").append(Locale.getDefault().getLanguage()).append('\n');
        // Only a package for tests listens to this, see docs/android.md.
        File tests = new File(getFilesDir(), "test-variables");
        if ((getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0 && tests.isFile()) {
            try {
                all.append(new String(Files.readAllBytes(tests.toPath()), StandardCharsets.UTF_8));
            } catch (IOException e) {
                e.printStackTrace();
            }
        }
        return all.toString();
    }

    /** The whole screen, the bars come with a swipe from the edge. */
    private void whole() {
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars != null) {
                bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                bars.hide(WindowInsets.Type.systemBars());
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (touch == null) return;
        if (focused) whole();
        else touch.letGo();
        hands.focused(focused);
        if (focused) updates.look();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (touch == null) return;
        air.acquire();
        Native.resume();
        updates.back();
    }

    @Override
    protected void onPause() {
        if (touch != null) {
            touch.letGo();
            hands.letGo();
            Native.pause();
            air.release();
        }
        super.onPause();
    }

    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        measure(picture.getWidth(), picture.getHeight());
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {}

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        measure(width, height);
        // A screen that can do more shall do it.
        if (Build.VERSION.SDK_INT >= 30) holder.getSurface().setFrameRate(fastest(), Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
        Native.surface(holder.getSurface());
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        Native.surface(null);
    }

    private float fastest() {
        float best = 60;
        if (picture.getDisplay() != null) for (float rate : picture.getDisplay().getSupportedRefreshRates()) best = Math.max(best, rate);
        return Math.min(best, 120);
    }

    private void measure(int width, int height) {
        if (width <= 0 || height <= 0) return;
        android.view.Display display = picture.getDisplay();
        Native.size(width, height, getResources().getDisplayMetrics().density, display == null ? 60 : Build.VERSION.SDK_INT >= 30 ? fastest() : display.getRefreshRate());
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        return hands.key(event) || super.dispatchKeyEvent(event);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return hands.motion(event) || super.dispatchGenericMotionEvent(event);
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (Native.home() != 0) moveTaskToBack(true);
        else touch.back();
    }

    // What the game calls, always from threads of its own.

    void situation(int state, int[] fields, float point) {
        runOnUiThread(() -> {
            touch.situation(state, fields, point);
            hands.situation(state, point);
            updates.look();
        });
    }

    void capture(boolean on) {
        runOnUiThread(() -> hands.capture(on));
    }

    void leave(String why) {
        runOnUiThread(() -> {
            if (why.isEmpty()) {
                end();
                return;
            }
            new AlertDialog.Builder(this).setMessage(R.string.failed).setCancelable(false).setPositiveButton(R.string.close, (d, w) -> end()).show();
        });
    }

    private void end() {
        finishAndRemoveTask();
        // The game keeps much in places that only a new process clears.
        System.exit(0);
    }

    void again() {
        startActivity(Intent.makeRestartActivityTask(getComponentName()));
        System.exit(0);
    }

    void copy(String text) {
        runOnUiThread(() -> clipboard().setPrimaryClip(ClipData.newPlainText("Forger", text)));
    }

    String paste() {
        ClipData data = clipboard().getPrimaryClip();
        return data == null || data.getItemCount() == 0 ? "" : data.getItemAt(0).coerceToText(this).toString();
    }

    private ClipboardManager clipboard() {
        return (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
    }

    String redirect(String url) {
        return Net.redirect(url);
    }

    long fetch(String url, String file, long most) {
        return Net.fetch(url, file, most, updates);
    }

    boolean install(String file) {
        runOnUiThread(() -> updates.install(new File(file)));
        return true;
    }

    void await(String version, String url) {
        updates.await(version, url);
    }

    void offer(String version, String file) {
        updates.offer(version, file);
    }
}
