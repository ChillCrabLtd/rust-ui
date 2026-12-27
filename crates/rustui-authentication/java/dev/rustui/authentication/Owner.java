package dev.rustui.authentication;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;
import dev.rustui.Closure;

/** Asks for the owner of the device, with the system's own dialog. */
final class Owner {
    /** The numbers of {@code lib.rs}. */
    private static final int YES = 0, CANCELLED = 1, UNAVAILABLE = 2;
    private static final int NONE = 0, FINGERPRINT = 1, FACE = 2, IRIS = 4;
    /** From before Android 10, where {@link BiometricManager} is missing. */
    private static final String NOT_HERE = "This device cannot recognise its owner", NOT_SET_UP = "Nothing is set up to recognise the owner";
    private static final String NO_LOCK = "This device has no screen lock";

    private Owner() {}

    static int kind(Context context) {
        PackageManager has = context.getPackageManager();
        return has.hasSystemFeature(PackageManager.FEATURE_FINGERPRINT) ? FINGERPRINT
                : has.hasSystemFeature("android.hardware.biometrics.face") ? FACE
                : has.hasSystemFeature("android.hardware.biometrics.iris") ? IRIS : NONE;
    }

    /** Why the owner cannot be asked, or null if they can. */
    @SuppressWarnings("deprecation")
    static String problem(Context context, boolean passcode) {
        if (passcode) {
            return context.getSystemService(KeyguardManager.class).isDeviceSecure() ? null : NO_LOCK;
        }
        if (Build.VERSION.SDK_INT < 28 || kind(context) == NONE) {
            return NOT_HERE;
        }
        if (Build.VERSION.SDK_INT < 29) {
            return null;
        }
        BiometricManager manager = context.getSystemService(BiometricManager.class);
        int can = Build.VERSION.SDK_INT >= 30 ? manager.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK) : manager.canAuthenticate();
        return can == BiometricManager.BIOMETRIC_SUCCESS ? null : can == BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED ? NOT_SET_UP : NOT_HERE;
    }

    /** The screen that unlocks the device, which before Android 10 is what can ask for a passcode. */
    @SuppressWarnings("deprecation")
    static Intent screen(Context context, String reason) {
        return context.getSystemService(KeyguardManager.class).createConfirmDeviceCredentialIntent(null, reason);
    }

    /** The closure gets one of the numbers and some words, once. */
    @SuppressWarnings("deprecation")
    static CancellationSignal ask(Activity activity, String reason, boolean passcode, Closure answer) {
        CancellationSignal stop = new CancellationSignal();
        String title = String.valueOf(activity.getApplicationInfo().loadLabel(activity.getPackageManager()));
        BiometricPrompt.Builder prompt = new BiometricPrompt.Builder(activity).setTitle(title).setDescription(reason);
        if (!passcode) {
            prompt.setNegativeButton(activity.getString(android.R.string.cancel), activity.getMainExecutor(),
                    (dialog, which) -> answer.call("answer", CANCELLED, ""));
        }
        if (Build.VERSION.SDK_INT >= 30) {
            int biometrics = BiometricManager.Authenticators.BIOMETRIC_WEAK;
            prompt.setAllowedAuthenticators(passcode ? biometrics | BiometricManager.Authenticators.DEVICE_CREDENTIAL : biometrics);
        } else if (passcode) {
            prompt.setDeviceCredentialAllowed(true);
        }
        prompt.build().authenticate(stop, activity.getMainExecutor(), new Answer(answer));
        return stop;
    }

    /** Hears from the dialog. It is a class of its own, as Android 8 does not have the one that it extends. */
    private static final class Answer extends BiometricPrompt.AuthenticationCallback {
        private final Closure answer;

        Answer(Closure answer) {
            this.answer = answer;
        }

        @Override
        public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
            answer.call("answer", YES, "");
        }

        @Override
        public void onAuthenticationError(int error, CharSequence words) {
            switch (error) {
                case BiometricPrompt.BIOMETRIC_ERROR_CANCELED:
                case BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED:
                case BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT:
                    answer.call("answer", CANCELLED, "");
                    break;
                default:
                    answer.call("answer", UNAVAILABLE, String.valueOf(words));
            }
        }
    }
}
