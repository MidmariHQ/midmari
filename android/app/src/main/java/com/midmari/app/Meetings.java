package com.midmari.app;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.CalendarContract.Calendars;
import android.provider.CalendarContract.Events;
import android.provider.CalendarContract.Instances;
import java.util.TimeZone;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The calendars that the apps of a phone share. The Rust part decides what each event means. Times are in seconds. */
public final class Meetings {
    private Meetings() {}

    /** [{id, name, writable}, ...] */
    public static String calendars(Context context) throws JSONException {
        JSONArray all = new JSONArray();
        String[] columns = {Calendars._ID, Calendars.CALENDAR_DISPLAY_NAME, Calendars.CALENDAR_ACCESS_LEVEL};
        try (Cursor row = context.getContentResolver().query(Calendars.CONTENT_URI, columns, null, null, null)) {
            while (row != null && row.moveToNext()) {
                all.put(new JSONObject()
                        .put("id", row.getString(0))
                        .put("name", row.isNull(1) ? "" : row.getString(1))
                        .put("writable", row.getInt(2) >= Calendars.CAL_ACCESS_CONTRIBUTOR));
            }
        }
        return all.toString();
    }

    /** The events between two times, with one entry for each day of an event that repeats. */
    public static String events(Context context, long from, long to) throws JSONException {
        Uri.Builder range = Instances.CONTENT_URI.buildUpon();
        ContentUris.appendId(range, from * 1000);
        ContentUris.appendId(range, to * 1000);
        String[] columns = {
            Instances.EVENT_ID, Instances.CALENDAR_ID, Instances.TITLE, Instances.BEGIN, Instances.END, Instances.DESCRIPTION,
            Instances.RRULE, Instances.RDATE, Instances.ORIGINAL_ID, Instances.ORIGINAL_INSTANCE_TIME,
            Instances.ALL_DAY, Instances.STATUS, Instances.AVAILABILITY, Instances.SELF_ATTENDEE_STATUS,
        };
        JSONArray all = new JSONArray();
        try (Cursor row = context.getContentResolver().query(range.build(), columns, null, null, Instances.BEGIN)) {
            while (row != null && row.moveToNext()) {
                // An event that repeats is known by its first time, also after a person moved one day of it.
                boolean moved = !row.isNull(8);
                boolean repeats = !row.isNull(6) || !row.isNull(7);
                String id = row.getString(moved ? 8 : 0);
                if (moved || repeats) {
                    id += "@" + row.getLong(moved ? 9 : 3) / 1000;
                }
                boolean takesTime = row.getInt(10) == 0
                        && (row.isNull(11) || row.getInt(11) != Events.STATUS_CANCELED)
                        && row.getInt(12) != Events.AVAILABILITY_FREE
                        && row.getInt(13) != android.provider.CalendarContract.Attendees.ATTENDEE_STATUS_DECLINED;
                all.put(new JSONObject()
                        .put("event", row.getString(0))
                        .put("calendar", row.getString(1))
                        .put("id", id)
                        .put("name", row.isNull(2) ? "" : row.getString(2))
                        .put("from", row.getLong(3) / 1000)
                        .put("to", row.getLong(4) / 1000)
                        .put("notes", row.isNull(5) ? "" : row.getString(5))
                        .put("takes_time", takesTime));
            }
        }
        return all.toString();
    }

    /** Writes an event, as a new one when `event` is empty. False when the calendar does not take it. */
    public static boolean put(Context context, String calendar, String event, String name, long from, long to, String notes) {
        ContentValues values = new ContentValues();
        values.put(Events.CALENDAR_ID, Long.parseLong(calendar));
        values.put(Events.TITLE, name);
        values.put(Events.DTSTART, from * 1000);
        values.put(Events.DTEND, to * 1000);
        values.put(Events.DESCRIPTION, notes);
        values.put(Events.EVENT_TIMEZONE, TimeZone.getDefault().getID());
        ContentResolver store = context.getContentResolver();
        if (event.isEmpty()) {
            return store.insert(Events.CONTENT_URI, values) != null;
        }
        return store.update(place(event), values, null, null) > 0;
    }

    public static boolean remove(Context context, String event) {
        return context.getContentResolver().delete(place(event), null, null) > 0;
    }

    private static Uri place(String event) {
        return ContentUris.withAppendedId(Events.CONTENT_URI, Long.parseLong(event));
    }
}
