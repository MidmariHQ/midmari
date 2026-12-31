package com.midmari.app;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Build;
import android.os.SystemClock;
import android.text.format.DateUtils;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.view.View;
import android.widget.RemoteViews;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The notification that stays while a session goes on and the app is not on the screen. It has the design of the one on an
 * iPhone, so it brings its own layouts: a closed one of two rows, and an open one with more words.
 */
final class Lasting {
    static final String DISMISSED = "com.midmari.app.DISMISSED";
    static final String PRESSED = "com.midmari.app.PRESSED";
    static final int NOTE = 3;
    private static final String CHANNEL = "session";
    /** Android can be late with a change. After this time, the step is over for sure. */
    private static final long LATE = TimeUnit.MINUTES.toMillis(10);

    /** The bar moves this many times in a round. */
    private static final long PARTS = 200;
    /** Android drops the updates of an app that sends too many. */
    private static final long QUICKEST = 1_000;

    /** The height of the line, its gaps, and the height of its view, in dp. The first two are as on an iPhone. */
    private static final float LINE = 6;
    private static final float GAP = 3;
    private static final float ROOM = 13;
    /** The height of a dot, and the room of all, in dp. */
    private static final float DOT = 5;
    private static final float DOTS = 100;
    /** What lies beside the line on a phone held upright: the icon and the edges, and the arrow of a closed card. */
    private static final float BESIDE_OPEN = 100;
    private static final float BESIDE_CLOSED = 136;

    private Lasting() {}

    /** Shows a step in a process where no session goes on, because Android ended the one that had it. */
    static void show(Context context, JSONObject step, long end) throws JSONException {
        if (!isDismissed(context)) {
            context.getSystemService(NotificationManager.class).notify(NOTE, note(context, step, end, false));
        }
    }

    /** A person who took it away does not want it back at the next step. */
    static boolean isDismissed(Context context) {
        return Alerts.store(context).getBoolean("dismissed", false);
    }

    static void dismiss(Context context) {
        Alerts.store(context).edit().putBoolean("dismissed", true).commit();
    }

    /** The next session shows it again. */
    static void welcome(Context context) {
        Alerts.store(context).edit().remove("dismissed").commit();
    }

    /**
     * Draws a step: {routine, title, text, button, skip, stop, channel, runs, done, until, beside, mirrored,
     * round: {text, now, dots} or null,
     * bar: [[seconds, kind], ...]}. `end` is a time of SystemClock.elapsedRealtime, or 0 when the time stands still.
     * Only an app that is alive can answer to `buttons`.
     */
    static Notification note(Context context, JSONObject step, long end, boolean buttons) throws JSONException {
        NotificationManager notes = context.getSystemService(NotificationManager.class);
        // Android hides a channel of low importance on some lock screens. The alerts make the sound.
        NotificationChannel channel =
                new NotificationChannel(CHANNEL, step.getString("channel"), NotificationManager.IMPORTANCE_DEFAULT);
        channel.setSound(null, null);
        channel.enableVibration(false);
        notes.createNotificationChannel(channel);

        boolean counts = end > 0;
        long left = Math.max(0, end - SystemClock.elapsedRealtime());
        Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        Intent dismissed = new Intent(context, Alerts.class).setAction(DISMISSED);
        Notification.Builder note = new Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.icon_alert)
                .setColor(context.getColor(R.color.accent))
                .setSubText(step.getString("routine"))
                // The layouts show these too. A watch and a screen reader have only the words.
                .setContentTitle(step.getString("title"))
                .setContentText(step.getString("text"))
                .setStyle(new Notification.DecoratedCustomViewStyle())
                .setCustomContentView(card(context, step, end, left, buttons, false))
                .setCustomBigContentView(card(context, step, end, left, buttons, true))
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setContentIntent(PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE))
                .setDeleteIntent(PendingIntent.getBroadcast(context, 0, dismissed, PendingIntent.FLAG_IMMUTABLE));
        if (!buttons && counts) {
            // Nobody takes this one away when Android forgets the next alert.
            note.setTimeoutAfter(left + LATE);
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            note.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        return note.build();
    }

    /** One of the two sizes. It has no ground of its own, because Android already draws a see-through card around it. */
    private static RemoteViews card(Context context, JSONObject step, long end, long left, boolean buttons, boolean isOpen)
            throws JSONException {
        boolean mirrored = step.getBoolean("mirrored");
        int layout = isOpen
                ? (mirrored ? R.layout.open_mirrored : R.layout.open)
                : (mirrored ? R.layout.small_mirrored : R.layout.small);
        RemoteViews card = new RemoteViews(context.getPackageName(), layout);
        JSONArray bar = step.getJSONArray("bar");
        int until = step.getInt("until");
        int done = end > 0 ? Math.max(step.getInt("done"), until - (int) (left / 1000)) : step.getInt("done");
        int color = color(kind(bar, until));

        boolean counts = end > 0;
        boolean stands = !counts && bar.length() > 0;
        card.setViewVisibility(R.id.counts, counts ? View.VISIBLE : View.GONE);
        card.setViewVisibility(R.id.still, stands ? View.VISIBLE : View.GONE);
        if (counts) {
            card.setChronometer(R.id.counts, end, null, true);
            card.setChronometerCountDown(R.id.counts, true);
        } else if (stands) {
            card.setTextViewText(R.id.still, DateUtils.formatElapsedTime(Math.max(0, until - done)));
        }
        long seconds = counts ? left / 1000 : until - done;
        for (int time : new int[] {R.id.counts, R.id.still}) {
            paint(context, card, time, color);
            if (seconds >= 3600) {
                card.setTextViewTextSize(time, TypedValue.COMPLEX_UNIT_DIP, isOpen ? 26 : 18);
            }
        }
        // Without a time, the words need its room.
        boolean isApart = counts || stands;
        words(context, card, R.id.title, R.id.text, step, color);
        if (isOpen) {
            card.setTextViewText(R.id.text, step.getString("beside"));
            words(context, card, R.id.wide_title, R.id.wide_text, step, color);
            round(context, card, step.optJSONObject("round"), color);
            card.setViewVisibility(R.id.apart, isApart ? View.VISIBLE : View.GONE);
            card.setViewVisibility(R.id.together, isApart ? View.GONE : View.VISIBLE);
        } else {
            card.setViewVisibility(R.id.text, isApart ? View.GONE : View.VISIBLE);
        }
        card.setViewVisibility(R.id.line, bar.length() > 0 ? View.VISIBLE : View.GONE);
        if (bar.length() > 0) {
            card.setImageViewBitmap(R.id.line, line(context, bar, done, isOpen));
        }

        String button = step.getString("button");
        boolean presses = buttons && !button.isEmpty();
        card.setViewVisibility(R.id.buttons, presses ? View.VISIBLE : View.GONE);
        if (presses) {
            boolean runs = step.getBoolean("runs");
            card.setImageViewResource(R.id.first_icon, runs ? R.drawable.icon_pause : R.drawable.icon_go);
            press(context, card, R.id.first, button, runs ? Running.PAUSE : Running.GO);
            press(context, card, R.id.stop, step.getString("stop"), Running.STOP);
            press(context, card, R.id.skip, step.getString("skip"), Running.SKIP);
        }
        return card;
    }

    /** The round under the countdown, with a dot for each, as on the timer screen. */
    private static void round(Context context, RemoteViews card, JSONObject round, int color) throws JSONException {
        int dots = round == null ? 0 : round.getInt("dots");
        card.setViewVisibility(R.id.round, round == null ? View.GONE : View.VISIBLE);
        card.setViewVisibility(R.id.dots, dots == 0 ? View.GONE : View.VISIBLE);
        if (round != null) {
            card.setTextViewText(R.id.round, round.getString("text"));
        }
        if (dots == 0) {
            return;
        }
        float dp = context.getResources().getDisplayMetrics().density;
        float size = Math.min(DOT, DOTS / (dots * 1.7f)) * dp;
        float height = DOT * dp;
        Bitmap picture = Bitmap.createBitmap((int) Math.ceil(size * (dots * 1.7f - 0.7f)), (int) Math.ceil(height),
                Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(picture);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        for (int i = 0; i < dots; i++) {
            paint.setColor(context.getColor(i < round.getInt("now") ? color : R.color.ahead));
            canvas.drawCircle(size * (i * 1.7f + 0.5f), height / 2, size / 2, paint);
        }
        card.setImageViewBitmap(R.id.dots, picture);
    }

    private static void words(Context context, RemoteViews card, int title, int text, JSONObject step, int color)
            throws JSONException {
        card.setTextViewText(title, step.getString("title"));
        paint(context, card, title, color);
        card.setTextViewText(text, step.getString("text"));
    }

    /** From Android 12 on, the color follows the theme of the phone without a new notification. */
    private static void paint(Context context, RemoteViews card, int text, int color) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            card.setColor(text, "setTextColor", color);
        } else {
            card.setTextColor(text, context.getColor(color));
        }
    }

    /** The milliseconds until the bar has moved by a part that a person can see, or 0 when it has nothing to move. */
    static long pace(JSONObject step) throws JSONException {
        JSONArray bar = step.getJSONArray("bar");
        long all = 0;
        for (int i = 0; i < bar.length(); i++) {
            all += bar.getJSONArray(i).getInt(0);
        }
        return all == 0 ? 0 : Math.max(QUICKEST, all * 1000 / PARTS);
    }

    static void forget(Context context) {
        context.getSystemService(NotificationManager.class).cancel(NOTE);
    }

    /** A button is an icon, and a screen reader says its word. */
    private static void press(Context context, RemoteViews card, int button, String word, int what) {
        Intent press = new Intent(context, Alerts.class).setAction(PRESSED).putExtra("what", what);
        // The number keeps the buttons apart, because Android does not look at the extras.
        card.setOnClickPendingIntent(button, PendingIntent.getBroadcast(context, what, press,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
        card.setContentDescription(button, word);
    }

    /**
     * The round as a line of its steps, like the ring. What is over has the color of its step, and the rest is gray. It is a picture, because a
     * layout of a notification has no view for it. The time runs from left to right in every language.
     */
    private static Bitmap line(Context context, JSONArray bar, int done, boolean isOpen) throws JSONException {
        DisplayMetrics screen = context.getResources().getDisplayMetrics();
        float dp = screen.density;
        float beside = isOpen ? BESIDE_OPEN : BESIDE_CLOSED;
        float width = Math.min(screen.widthPixels, screen.heightPixels) - beside * dp;
        float top = (ROOM - LINE) * dp / 2;
        float bottom = top + LINE * dp;
        Bitmap picture = Bitmap.createBitmap((int) width, (int) Math.ceil(ROOM * dp), Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(picture);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        float all = 0;
        for (int i = 0; i < bar.length(); i++) {
            all += bar.getJSONArray(i).getInt(0);
        }
        float now = width * Math.min(1, done / all);
        float from = 0;
        for (int i = 0; i < bar.length(); i++) {
            float next = from + width * bar.getJSONArray(i).getInt(0) / all;
            // A short step keeps most of its length.
            float to = i + 1 < bar.length() ? next - Math.min(GAP * dp, (next - from) * 0.4f) : next;
            float round = Math.min(to - from, bottom - top) / 2;
            paint.setColor(context.getColor(R.color.ahead));
            canvas.drawRoundRect(from, top, to, bottom, round, round, paint);
            if (now > from) {
                canvas.save();
                canvas.clipRect(from, top, now, bottom);
                paint.setColor(context.getColor(color(bar.getJSONArray(i).getString(1))));
                canvas.drawRoundRect(from, top, to, bottom, round, round, paint);
                canvas.restore();
            }
            from = next;
        }
        return picture;
    }

    /** The kind of the part of the bar that ends at this time. */
    private static String kind(JSONArray bar, int until) throws JSONException {
        int before = 0;
        for (int i = 0; i < bar.length(); i++) {
            before += bar.getJSONArray(i).getInt(0);
            if (before >= until) {
                return bar.getJSONArray(i).getString(1);
            }
        }
        return "rest";
    }

    private static int color(String kind) {
        switch (kind) {
            case "focus":
                return R.color.focus;
            case "rest":
                return R.color.rest;
            default:
                return R.color.prepare;
        }
    }
}
