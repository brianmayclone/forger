package io.github.brianmayclone.forger;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.widget.Toast;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;

/** Hands a newer version to Android. Only the player can say yes to it. */
final class Installer {
    private Installer() {}

    static boolean begin(Activity game, File file) {
        if (!game.getPackageManager().canRequestPackageInstalls()) {
            // Android wants this once for every app that brings others.
            game.runOnUiThread(() -> {
                Toast.makeText(game, R.string.allow, Toast.LENGTH_LONG).show();
                game.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + game.getPackageName())));
            });
            return true;
        }
        new Thread(() -> {
            try {
                hand(game, file);
            } catch (IOException | RuntimeException e) {
                e.printStackTrace();
                Native.refused();
            }
        }, "install").start();
        return true;
    }

    private static void hand(Activity game, File file) throws IOException {
        PackageInstaller installer = game.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams about = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        about.setAppPackageName(game.getPackageName());
        about.setSize(file.length());
        int id = installer.createSession(about);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (InputStream in = Files.newInputStream(file.toPath()); OutputStream out = session.openWrite("forger", 0, file.length())) {
                byte[] part = new byte[1 << 16];
                for (int n; (n = in.read(part)) > 0; ) out.write(part, 0, n);
                session.fsync(out);
            }
            // Android adds what it has to say, so this one may change.
            int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            Intent answer = new Intent(game, Answer.class);
            session.commit(PendingIntent.getBroadcast(game, id, answer, flags).getIntentSender());
        }
    }

    /** What Android says to it. */
    public static final class Answer extends BroadcastReceiver {
        @Override
        @SuppressWarnings("deprecation")
        public void onReceive(Context context, Intent intent) {
            int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                Intent question = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                if (question != null) context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } else if (status != PackageInstaller.STATUS_SUCCESS && status != PackageInstaller.STATUS_FAILURE_ABORTED) {
                android.util.Log.w("forger", "not installed: " + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
                Native.refused();
            }
        }
    }
}
