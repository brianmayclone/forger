package io.github.brianmayclone.forger;

import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.provider.Settings;
import java.io.File;

/**
 * Asks the player about a newer version, only on the first page and never
 * while somebody plays: whether it may come over a network that costs, and
 * whether it shall be installed now.
 */
final class Updates {
    private final Game game;
    private final ConnectivityManager network;
    /** Questions that wait for the first page, and the open one. */
    private Runnable costs, ready;
    private AlertDialog open;
    /** The player went to the settings to allow it. */
    private File allowed;
    private volatile boolean agreed;

    Updates(Game game) {
        this.game = game;
        network = (ConnectivityManager) game.getSystemService(Context.CONNECTIVITY_SERVICE);
    }

    /** Whether loading has to stop until there is Wi-Fi or a yes. */
    boolean waits() {
        return !agreed && network.isActiveNetworkMetered();
    }

    /** Returns when the package may be loaded. Called by the thread that looks for versions. */
    void await(String version, String url) {
        if (!waits()) return;
        long size = Net.size(url);
        String text = game.getString(R.string.costs, version.replaceFirst("^v", ""), Math.max(1, size / 1_000_000));
        game.runOnUiThread(() -> {
            costs = () -> ask(text, R.string.load, () -> agreed = true);
            look();
        });
        while (waits()) android.os.SystemClock.sleep(2000);
        game.runOnUiThread(() -> costs = null);
    }

    void offer(String version, String file) {
        String text = game.getString(R.string.ready, version.replaceFirst("^v", ""));
        game.runOnUiThread(() -> {
            ready = () -> ask(text, R.string.now, () -> install(new File(file)));
            look();
        });
    }

    /** Asks what is to be asked, if this is a good moment. */
    void look() {
        if (open != null || Native.home() == 0 || !game.hasWindowFocus()) return;
        Runnable question = costs != null ? costs : ready;
        if (question == null) return;
        // "Later" means not before the next start. The button stays there.
        if (question == costs) costs = null;
        else ready = null;
        question.run();
    }

    private void ask(String text, int yes, Runnable then) {
        open = new AlertDialog.Builder(game, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setMessage(text)
            .setPositiveButton(yes, (d, w) -> then.run())
            .setNegativeButton(R.string.later, null)
            .setOnDismissListener(d -> open = null)
            .show();
    }

    /** Called with the button of the first page, too. */
    void install(File file) {
        if (game.getPackageManager().canRequestPackageInstalls()) {
            Installer.begin(game, file);
            return;
        }
        // Android wants this once for every app that brings others.
        ask(game.getString(R.string.allow), R.string.settings, () -> {
            allowed = file;
            game.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + game.getPackageName())));
        });
    }

    /** Back from the settings, perhaps. */
    void back() {
        File file = allowed;
        allowed = null;
        if (file != null && game.getPackageManager().canRequestPackageInstalls()) Installer.begin(game, file);
    }
}
