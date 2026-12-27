package dev.rustui.system;

import android.app.KeyguardManager;
import android.content.Context;
import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyPermanentlyInvalidatedException;
import android.security.keystore.KeyProperties;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.security.MessageDigest;
import javax.crypto.AEADBadTagException;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Keeps secrets in files that only this app can read, encrypted with keys that never leave the hardware of the device.
 * The files are not part of backups, as the keys are not either.
 */
final class Secrets {
    private static final String STORE = "AndroidKeyStore";
    private static final String CIPHER = "AES/GCM/NoPadding";
    private static final int TAG_BITS = 128;
    /** How long a key can be used after the user has unlocked the device, in seconds: always. */
    private static final int ALWAYS = Integer.MAX_VALUE;
    /** The numbers of {@code keychain.rs}, which are also what a file begins with. */
    private static final int WHEN_UNLOCKED = 0, AFTER_FIRST_UNLOCK = 1, WITH_PASSCODE = 2;

    private Secrets() {}

    static synchronized void keep(Context context, String service, String name, byte[] secret, int when)
            throws GeneralSecurityException, IOException {
        if (when == WITH_PASSCODE && !context.getSystemService(KeyguardManager.class).isDeviceSecure()) {
            throw new GeneralSecurityException("This device has no screen lock");
        }
        byte[] id = id(service, name);
        Cipher cipher = Cipher.getInstance(CIPHER);
        try {
            cipher.init(Cipher.ENCRYPT_MODE, key(when, true));
        } catch (KeyPermanentlyInvalidatedException e) {
            store().deleteEntry(alias(when));
            cipher.init(Cipher.ENCRYPT_MODE, key(when, true));
        }
        cipher.updateAAD(id);
        byte[] start = cipher.getIV();
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        all.write(when);
        all.write(start.length);
        all.write(start);
        all.write(cipher.doFinal(secret));
        File file = file(context, id), next = new File(file.getPath() + ".new");
        Files.createDirectories(file.getParentFile().toPath());
        Files.write(next.toPath(), all.toByteArray());
        Files.move(next.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
    }

    /** The secret, or null if there is none, or if the key for it is gone. */
    static synchronized byte[] find(Context context, String service, String name) throws GeneralSecurityException, IOException {
        byte[] id = id(service, name);
        File file = file(context, id);
        if (!file.exists()) {
            return null;
        }
        byte[] all = Files.readAllBytes(file.toPath());
        try {
            SecretKey key = key(all[0], false);
            if (key != null) {
                Cipher cipher = Cipher.getInstance(CIPHER);
                cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BITS, all, 2, all[1]));
                cipher.updateAAD(id);
                int start = 2 + all[1];
                return cipher.doFinal(all, start, all.length - start);
            }
        } catch (KeyPermanentlyInvalidatedException | AEADBadTagException | IndexOutOfBoundsException e) {
            System.err.println("rustui: a secret cannot be read any more: " + e);
        }
        Files.delete(file.toPath());
        return null;
    }

    static synchronized void forget(Context context, String service, String name) throws GeneralSecurityException, IOException {
        Files.deleteIfExists(file(context, id(service, name)).toPath());
    }

    private static byte[] id(String service, String name) throws GeneralSecurityException {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        byte[] first = service.getBytes(StandardCharsets.UTF_8);
        digest.update((first.length + ":").getBytes(StandardCharsets.UTF_8));
        digest.update(first);
        return digest.digest(name.getBytes(StandardCharsets.UTF_8));
    }

    private static File file(Context context, byte[] id) {
        StringBuilder name = new StringBuilder();
        for (byte b : id) {
            name.append(String.format("%02x", b));
        }
        return new File(new File(context.getNoBackupFilesDir(), "rustui-keychain"), name.toString());
    }

    private static String alias(int when) {
        return "dev.rustui.keychain." + when;
    }

    private static KeyStore store() throws GeneralSecurityException, IOException {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        return store;
    }

    private static SecretKey key(int when, boolean make) throws GeneralSecurityException, IOException {
        SecretKey known = (SecretKey) store().getKey(alias(when), null);
        if (known != null || !make) {
            return known;
        }
        KeyGenParameterSpec.Builder wanted = new KeyGenParameterSpec.Builder(alias(when), KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256);
        if (when != AFTER_FIRST_UNLOCK && Build.VERSION.SDK_INT >= 35) {
            wanted.setUnlockedDeviceRequired(true);
        }
        if (when == WITH_PASSCODE) {
            wanted.setUserAuthenticationRequired(true).setInvalidatedByBiometricEnrollment(false);
            if (Build.VERSION.SDK_INT >= 30) {
                wanted.setUserAuthenticationParameters(ALWAYS, KeyProperties.AUTH_DEVICE_CREDENTIAL | KeyProperties.AUTH_BIOMETRIC_STRONG);
            } else {
                wanted.setUserAuthenticationValidityDurationSeconds(ALWAYS);
            }
        }
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
        generator.init(wanted.build());
        return generator.generateKey();
    }
}
