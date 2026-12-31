package com.midmari.app;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioManager;
import android.media.AudioPlaybackConfiguration;

/** What the other apps play. */
final class Speakers {
    private Speakers() {}

    /**
     * Whether another app plays now, or the person is in a call. Android does not say whose a player is, so with `ours`, one of
     * them is the one of this app.
     */
    public static boolean others(Context context, boolean ours) {
        AudioManager sound = context.getSystemService(AudioManager.class);
        if (sound.getMode() != AudioManager.MODE_NORMAL) {
            return true;
        }
        int players = 0;
        for (AudioPlaybackConfiguration player : sound.getActivePlaybackConfigurations()) {
            if (isLong(player.getAudioAttributes().getUsage())) {
                players++;
            }
        }
        return players > (ours ? 1 : 0);
    }

    /** The clicks of keys and the sounds of notifications are short, so a scene goes on under them. */
    private static boolean isLong(int usage) {
        switch (usage) {
            case AudioAttributes.USAGE_MEDIA:
            case AudioAttributes.USAGE_GAME:
            case AudioAttributes.USAGE_VOICE_COMMUNICATION:
            case AudioAttributes.USAGE_NOTIFICATION_RINGTONE:
            case AudioAttributes.USAGE_ALARM:
            case AudioAttributes.USAGE_ASSISTANT:
            case AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE:
                return true;
            default:
                return false;
        }
    }
}
