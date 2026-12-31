package com.midmari.app;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.util.Log;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * The pages of Android for files. The page that picks a file gives its answer only to the activity that opened it, and the one
 * of the app does not pass it on. So this activity without a look of its own stands between them.
 */
public final class Pages extends Activity {
    private static final String KIND = "kind";
    private static final String PICTURES = "image/*";
    /** The longest side of a picture, which fits any phone. */
    private static final int LONGEST = 3000;

    /** Gives the place of a copy to the Rust part, or null. The Rust part adds this when it starts. */
    static native void picked(String path);

    /** The kind is a type of files, such as "audio/*". */
    public static void pick(Context context, String kind) {
        context.startActivity(new Intent(context, Pages.class).putExtra(KIND, kind));
    }

    public static void open(Context context, String page) {
        context.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(page)));
    }

    /** Moves a file to the downloads, where a person finds it. An older Android leaves it in the folder of the app. */
    public static void give(Context context, String path) throws IOException {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            return;
        }
        File file = new File(path);
        ContentValues about = new ContentValues();
        about.put(MediaStore.MediaColumns.DISPLAY_NAME, file.getName());
        about.put(MediaStore.MediaColumns.MIME_TYPE, path.endsWith(".csv") ? "text/csv" : "application/json");
        about.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS);
        Uri place = context.getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, about);
        if (place == null) {
            throw new IOException("Android gives no place in the downloads");
        }
        try (InputStream from = new FileInputStream(file);
                OutputStream to = context.getContentResolver().openOutputStream(place)) {
            copy(from, to);
        }
        if (!file.delete()) {
            Log.w("Midmari", "A second copy of the export stays in the folder of the app");
        }
    }

    @Override
    protected void onCreate(Bundle before) {
        super.onCreate(before);
        // Android makes this activity again after a turn of the phone, and its page is still open then.
        if (before != null) {
            return;
        }
        String kind = getIntent().getStringExtra(KIND);
        boolean pictures = PICTURES.equals(kind);
        Intent files = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(kind);
        boolean photos = pictures && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU;
        try {
            startActivityForResult(photos ? new Intent(MediaStore.ACTION_PICK_IMAGES).setType(PICTURES) : files, 0);
        } catch (ActivityNotFoundException e) {
            Log.w("Midmari", "Android has no page for files", e);
            tell(null);
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent answer) {
        Uri file = answer == null || result != RESULT_OK ? null : answer.getData();
        if (file == null) {
            tell(null);
            return;
        }
        boolean pictures = PICTURES.equals(getIntent().getStringExtra(KIND));
        // A file can come from the network. The right to read it lasts as long as this activity.
        new Thread(() -> {
            String path = null;
            try {
                path = keep(file, pictures).getPath();
            } catch (IOException | RuntimeException e) {
                Log.w("Midmari", "The file cannot be read: " + e.getClass().getName());
            }
            String kept = path;
            runOnUiThread(() -> tell(kept));
        }).start();
    }

    private void tell(String path) {
        try {
            picked(path);
        } catch (UnsatisfiedLinkError e) {
            // Android ended the app behind the page, and this is a new process without a Rust part.
            Log.w("Midmari", "Nobody waits for the file any more");
        }
        finish();
    }

    /** Copies the file into the cache. A photo is often in a format that the app does not read, so it becomes a JPG. */
    private File keep(Uri file, boolean picture) throws IOException {
        File folder = new File(getCacheDir(), "picked");
        folder.mkdirs();
        // Only the last file counts, and the app has its own copy of those before.
        File[] old = folder.listFiles();
        for (File each : old == null ? new File[0] : old) {
            each.delete();
        }
        if (picture && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            File copy = new File(folder, "photo.jpg");
            ImageDecoder.Source source = ImageDecoder.createSource(getContentResolver(), file);
            Bitmap shown = ImageDecoder.decodeBitmap(source, (decoder, about, from) -> {
                decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                int longest = Math.max(about.getSize().getWidth(), about.getSize().getHeight());
                if (longest > LONGEST) {
                    decoder.setTargetSize(
                            Math.max(1, about.getSize().getWidth() * LONGEST / longest),
                            Math.max(1, about.getSize().getHeight() * LONGEST / longest));
                }
            });
            try (OutputStream to = new FileOutputStream(copy)) {
                shown.compress(Bitmap.CompressFormat.JPEG, 90, to);
            }
            return copy;
        }
        File copy = new File(folder, name(file));
        try (InputStream from = getContentResolver().openInputStream(file); OutputStream to = new FileOutputStream(copy)) {
            copy(from, to);
        }
        return copy;
    }

    private String name(Uri file) {
        try (Cursor about = getContentResolver().query(file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (about != null && about.moveToFirst() && about.getString(0) != null) {
                // The name comes from another app, so it must not lead to another folder.
                return new File(about.getString(0)).getName();
            }
        }
        return "file";
    }

    private static void copy(InputStream from, OutputStream to) throws IOException {
        if (from == null || to == null) {
            throw new IOException("Android does not open the file");
        }
        byte[] part = new byte[1 << 16];
        for (int size = from.read(part); size >= 0; size = from.read(part)) {
            to.write(part, 0, size);
        }
    }
}
