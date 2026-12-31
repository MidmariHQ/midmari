package com.midmari.app;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The secrets of the app, such as the token of Slack. Android keeps keys and no texts, so a text lies in a file of the app that
 * only a key in the Keystore opens. The key never leaves the phone, and no other app can use it.
 */
public final class Secrets {
    private static final String STORE = "AndroidKeyStore";
    private static final String KEY = "secrets";
    private static final String CIPHER = "AES/GCM/NoPadding";
    /** GCM starts each text with this many random bytes, and signs it with this many bits. */
    private static final int START = 12;
    private static final int SIGN = 128;

    private Secrets() {}

    /** The secret, or null when there is none. */
    public static synchronized String read(Context context, String name) throws Exception {
        String kept = file(context).getString(name, null);
        if (kept == null) {
            return null;
        }
        byte[] bytes = Base64.decode(kept, Base64.NO_WRAP);
        Cipher cipher = Cipher.getInstance(CIPHER);
        cipher.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(SIGN, bytes, 0, START));
        cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
        return new String(cipher.doFinal(bytes, START, bytes.length - START), StandardCharsets.UTF_8);
    }

    public static synchronized void write(Context context, String name, String value) throws Exception {
        Cipher cipher = Cipher.getInstance(CIPHER);
        cipher.init(Cipher.ENCRYPT_MODE, key());
        cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
        byte[] closed = cipher.doFinal(value.getBytes(StandardCharsets.UTF_8));
        byte[] bytes = Arrays.copyOf(cipher.getIV(), START + closed.length);
        System.arraycopy(closed, 0, bytes, START, closed.length);
        save(file(context).edit().putString(name, Base64.encodeToString(bytes, Base64.NO_WRAP)));
    }

    public static synchronized void delete(Context context, String name) throws Exception {
        save(file(context).edit().remove(name));
    }

    /** Slack takes an old token only once, so the new one has to be on the disk before its first use. */
    private static void save(SharedPreferences.Editor change) throws GeneralSecurityException {
        if (!change.commit()) {
            throw new GeneralSecurityException("The file for the secrets is not written");
        }
    }

    private static SharedPreferences file(Context context) {
        return context.getSharedPreferences("secrets", Context.MODE_PRIVATE);
    }

    private static Key key() throws Exception {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        Key key = store.getKey(KEY, null);
        if (key != null) {
            return key;
        }
        KeyGenerator maker = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
        maker.init(new KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return maker.generateKey();
    }
}
