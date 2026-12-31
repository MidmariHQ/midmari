package com.midmari.app;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.Log;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Tells the next alerts while Android stops the app. An alarm can start the process again, and then no Rust runs in it. So the
 * list is on the disk, and this class needs nothing else.
 */
public final class Alerts extends BroadcastReceiver {
    private static final int NOTE = 1;
    private static final String SOUND = "changes";
    private static final String SILENT = "changes-silent";

    /** An alert that goes by itself, because the lasting notification says the same. */
    private static final long SHORT = 15_000;

    /** The time that the app has to answer to a button before the phone sleeps again. */
    private static final long ANSWER = 10_000;

    /** Android rings no alarm sooner than this. */
    private static final long SOONEST = 5_000;

    /**
     * Takes a list of alerts: [[milliseconds of SystemClock.elapsedRealtime, title, text, step], ...], the next one first.
     * A step is what Lasting shows from that moment on, or null. `channel` is the name of the channel for the alerts.
     */
    public static void plan(Context context, String list, boolean sound, String channel) {
        store(context).edit().putString("channel", channel).apply();
        keep(context, list, sound);
        wake(context, list);
    }

    /** Drops the alerts, and the notification that shows. */
    public static void forget(Context context) {
        store(context).edit().remove("list").remove("sound").commit();
        context.getSystemService(AlarmManager.class).cancel(alarm(context));
        context.getSystemService(NotificationManager.class).cancel(NOTE);
        if (!Running.isAlive()) {
            Lasting.forget(context);
        }
    }

    public static boolean allowed(Context context) {
        return context.getSystemService(NotificationManager.class).areNotificationsEnabled();
    }

    public static void openSettings(Context context) {
        context.startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, context.getPackageName()));
    }

    /** Shows a notification in the place of the one before. With `brief`, it goes by itself, because Lasting says the same. */
    public static void show(Context context, String title, String text, boolean sound, boolean brief, String name) {
        NotificationManager notes = context.getSystemService(NotificationManager.class);
        // Android keeps the sound of a channel for good, so each choice has a channel.
        NotificationChannel channel = new NotificationChannel(
                sound ? SOUND : SILENT,
                name,
                NotificationManager.IMPORTANCE_HIGH);
        if (!sound) {
            channel.setSound(null, null);
        }
        channel.enableVibration(true);
        notes.createNotificationChannel(channel);
        Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        notes.notify(NOTE, new Notification.Builder(context, channel.getId())
                .setSmallIcon(R.drawable.icon_alert)
                .setColor(context.getColor(R.color.accent))
                .setContentTitle(title)
                .setContentText(text)
                .setCategory(Notification.CATEGORY_REMINDER)
                .setShowWhen(true)
                .setAutoCancel(true)
                .setTimeoutAfter(brief ? SHORT : 0)
                .setContentIntent(PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE))
                .build());
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        SharedPreferences store = store(context);
        if (Lasting.DISMISSED.equals(intent.getAction())) {
            Lasting.dismiss(context);
            return;
        }
        if (Lasting.PRESSED.equals(intent.getAction())) {
            press(context, intent.getIntExtra("what", -1));
            return;
        }
        try {
            JSONArray list = new JSONArray(store.getString("list", "[]"));
            long now = SystemClock.elapsedRealtime();
            JSONArray due = null;
            // After a long wait, only the last change is still true.
            while (list.length() > 0 && list.getJSONArray(0).getLong(0) <= now) {
                due = list.getJSONArray(0);
                list.remove(0);
                Log.i("Midmari", "An alert is " + (now - due.getLong(0)) + " ms late, and " + list.length() + " are left");
            }
            boolean sound = store.getBoolean("sound", true);
            if (due != null) {
                JSONObject step = due.optJSONObject(3);
                // Without another alert, the step waits for the person.
                Running.next(context, step, list.length() > 0 ? list.getJSONArray(0).getLong(0) : 0);
                show(context, due.getString(1), due.getString(2), sound, step != null && !Lasting.isDismissed(context),
                        store.getString("channel", "Midmari"));
            }
            keep(context, list.toString(), sound);
            wake(context, list.toString());
        } catch (JSONException e) {
            Log.e("Midmari", "The list of alerts cannot be read", e);
        }
    }

    static SharedPreferences store(Context context) {
        return context.getSharedPreferences("alerts", Context.MODE_PRIVATE);
    }

    /** Android wakes the phone only for this call, and the app answers on another thread. */
    private static void press(Context context, int what) {
        context.getSystemService(PowerManager.class)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "midmari:press")
                .acquire(ANSWER);
        try {
            Running.press(what);
        } catch (UnsatisfiedLinkError e) {
            Log.e("Midmari", "No session is there to answer to a button", e);
        }
    }

    /** Android can end the process right after a call, so this waits for the disk. */
    private static void keep(Context context, String list, boolean sound) {
        store(context).edit().putString("list", list).putBoolean("sound", sound).commit();
    }

    /** Sets one alarm, for the first alert of the list. */
    private static void wake(Context context, String list) {
        long at;
        try {
            JSONArray all = new JSONArray(list);
            if (all.length() == 0) {
                return;
            }
            at = all.getJSONArray(0).getLong(0);
        } catch (JSONException e) {
            Log.e("Midmari", "The list of alerts cannot be read", e);
            return;
        }
        long left = Math.max(0, at - SystemClock.elapsedRealtime());
        if (left < SOONEST) {
            // The alarm stays, for a process that ends before this. The later of the two finds nothing to tell.
            Context app = context.getApplicationContext();
            app.getSystemService(PowerManager.class)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "midmari:alert")
                    .acquire(left + 1_000);
            new Handler(Looper.getMainLooper()).postDelayed(() -> new Alerts().onReceive(app, new Intent()), left);
        }
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        // Only Android 12 lets a person take this away. The alert is then late.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, alarm(context));
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, alarm(context));
        }
    }

    private static PendingIntent alarm(Context context) {
        Intent intent = new Intent(context, Alerts.class);
        return PendingIntent.getBroadcast(context, 0, intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }
}
