package io.github.brianmayclone.forger;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;

/** Loads files with the network and the certificates of Android. */
final class Net {
    private Net() {}

    private static HttpURLConnection open(String url) throws IOException {
        HttpURLConnection line = (HttpURLConnection) new URL(url).openConnection();
        line.setConnectTimeout(15000);
        line.setReadTimeout(30000);
        line.setRequestProperty("User-Agent", "Forger");
        // Otherwise there is no size to show how far it is.
        line.setRequestProperty("Accept-Encoding", "identity");
        return line;
    }

    /** Where an address leads to, empty if nowhere. */
    static String redirect(String url) {
        HttpURLConnection line = null;
        try {
            line = open(url);
            line.setInstanceFollowRedirects(false);
            line.setRequestMethod("HEAD");
            String to = line.getHeaderField("Location");
            return to == null ? "" : to;
        } catch (IOException | ClassCastException e) {
            return "";
        } finally {
            if (line != null) line.disconnect();
        }
    }

    static long size(String url) {
        HttpURLConnection line = null;
        try {
            line = open(url);
            line.setRequestMethod("HEAD");
            return line.getContentLengthLong();
        } catch (IOException | ClassCastException e) {
            return 0;
        } finally {
            if (line != null) line.disconnect();
        }
    }

    /**
     * The size, or why not: -1 the network, -2 the storage, -3 too large, -5 it waits for Wi-Fi, -404 nothing there.
     * Large files go on where they have stopped.
     */
    static long fetch(String url, String file, long most, Updates updates) {
        boolean large = most > 1 << 20;
        long there = large ? new File(file).length() : 0;
        HttpURLConnection line = null;
        try {
            line = open(url);
            if (there > 0) line.setRequestProperty("Range", "bytes=" + there + "-");
            int code = line.getResponseCode();
            if (code == 404) return -404;
            // All of it is there already.
            if (code == 416) return there;
            if (code != 200 && code != 206) return -1;
            if (code == 200) there = 0;
            long all = line.getContentLengthLong();
            if (all >= 0) all += there;
            if (all > most) return -3;
            try (InputStream in = line.getInputStream()) {
                return copy(in, file, there, all, most, large ? updates : null);
            }
        } catch (IOException | ClassCastException e) {
            return -1;
        } finally {
            if (line != null) line.disconnect();
        }
    }

    private static long copy(InputStream in, String file, long bytes, long all, long most, Updates updates) throws IOException {
        OutputStream out;
        try {
            out = new FileOutputStream(file, bytes > 0);
        } catch (IOException e) {
            return -2;
        }
        byte[] part = new byte[1 << 16];
        int parts = 0;
        try {
            for (int n; (n = in.read(part)) >= 0; ) {
                bytes += n;
                if (bytes > most) return -3;
                try {
                    out.write(part, 0, n);
                } catch (IOException e) {
                    return -2;
                }
                if (updates == null) continue;
                Native.progress(bytes, all);
                // The phone has left the Wi-Fi.
                if (++parts % 32 == 0 && updates.waits()) return -5;
            }
        } finally {
            out.close();
        }
        return all >= 0 && bytes != all ? -1 : bytes;
    }
}
