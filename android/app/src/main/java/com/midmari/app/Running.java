package com.midmari.app;

import android.annotation.SuppressLint;
import android.app.NotificationManager;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.util.Log;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Lives while a session goes on without the screen, and while the belt of a treadmill moves. Android freezes or ends an app
 * soon after its screen is gone. It leaves an app with this service alone, so the buttons work and the belt always stops.
 */
public final class Running extends Service {
    /** What a button of the notification asks for. The Rust part has the same numbers. */
    static final int PAUSE = 0;
    static final int GO = 1;
    static final int SKIP = 2;
    static final int STOP = 3;

    /** The service that lives now. All of these change together, and more than one thread uses them. */
    private static Running alive;
    private static JSONObject step;
    private static long end;
    private static boolean awake;

    private PowerManager.WakeLock lock;

    /** Moves the bar. Its clock stands still while the phone sleeps, so it never wakes the phone. */
    private final Handler clock = new Handler(Looper.getMainLooper());
    private final Runnable move = this::move;

    /** Nobody sees the bar while the screen is off, so it moves again when the screen comes on. */
    private final BroadcastReceiver screen = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            move();
        }
    };

    /**
     * Shows a step, and starts the service when it does not live yet. `ends` is a time of SystemClock.elapsedRealtime, or 0 when
     * the time stands still. With `wakes`, the processor stays awake, as a belt needs its commands on time.
     */
    public static synchronized void show(Context context, String now, long ends, boolean wakes) throws JSONException {
        show(context, new JSONObject(now), ends, wakes);
    }

    private static synchronized void show(Context context, JSONObject now, long ends, boolean wakes) throws JSONException {
        step = now;
        end = ends;
        awake = wakes;
        if (alive != null) {
            alive.update();
        } else {
            // The other call, for a start from the background, ends the app when the end of the session is too soon after it.
            Lasting.welcome(context);
            context.startService(new Intent(context, Running.class));
        }
    }

    public static synchronized void end(Context context) {
        step = null;
        if (alive != null) {
            alive.release();
            alive = null;
        } else {
            Lasting.forget(context);
        }
        context.stopService(new Intent(context, Running.class));
    }

    public static synchronized boolean isAlive() {
        return alive != null;
    }

    /** The next step, or null at the end of a session. An alert calls this, also in a process without a session. */
    static synchronized void next(Context context, JSONObject now, long ends) throws JSONException {
        if (alive == null) {
            if (now == null) {
                Lasting.forget(context);
            } else {
                Lasting.show(context, now, ends);
            }
        } else if (now != null) {
            show(context, now, ends, awake);
        } else if (!awake) {
            end(context);
        }
    }

    @Override
    public void onCreate() {
        registerReceiver(screen, new IntentFilter(Intent.ACTION_SCREEN_ON));
    }

    /** Passes a button on to the Rust part, which adds this when it starts. */
    static native void press(int what);

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        synchronized (Running.class) {
            if (step == null) {
                stopSelf();
                return START_NOT_STICKY;
            }
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    startForeground(Lasting.NOTE, Lasting.note(this, step, end, true),
                            ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
                } else {
                    startForeground(Lasting.NOTE, Lasting.note(this, step, end, true));
                }
                alive = this;
                hold();
                plan();
            } catch (RuntimeException | JSONException e) {
                // Android gives several reasons for a no. The app then stops a belt as it leaves the screen.
                Log.e("Midmari", "Android does not keep the app alive for a session", e);
                stopSelf();
                plain();
            }
        }
        // Without its Rust part, this service has nothing to do.
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        unregisterReceiver(screen);
        clock.removeCallbacks(move);
        synchronized (Running.class) {
            release();
            if (alive == this) {
                alive = null;
            }
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void update() throws JSONException {
        draw();
        hold();
        plan();
    }

    private void draw() throws JSONException {
        if (!Lasting.isDismissed(this)) {
            getSystemService(NotificationManager.class).notify(Lasting.NOTE, Lasting.note(this, step, end, true));
        }
    }

    private void move() {
        synchronized (Running.class) {
            // After the end of the step, the next change draws it.
            if (alive != this || step == null || end <= SystemClock.elapsedRealtime()) {
                return;
            }
            try {
                draw();
                plan();
            } catch (JSONException e) {
                Log.e("Midmari", "The step cannot be read", e);
            }
        }
    }

    /** Sets the next move of the bar. */
    private void plan() throws JSONException {
        clock.removeCallbacks(move);
        long pace = Lasting.pace(step);
        if (end > 0 && pace > 0 && getSystemService(PowerManager.class).isInteractive()) {
            clock.postDelayed(move, pace);
        }
    }

    /** Without the service, the session shows without buttons. */
    private void plain() {
        try {
            Lasting.show(this, step, end);
        } catch (JSONException e) {
            Log.e("Midmari", "The step cannot be read", e);
        }
    }

    /** The lock has no time limit, because a walk has none. Android takes it back when the process ends. */
    @SuppressLint("WakelockTimeout")
    private void hold() {
        if (!awake) {
            release();
        } else if (lock == null) {
            lock = getSystemService(PowerManager.class)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "midmari:belt");
            lock.acquire();
        }
    }

    private void release() {
        if (lock != null) {
            lock.release();
            lock = null;
        }
    }
}
