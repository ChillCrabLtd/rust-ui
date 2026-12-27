package dev.rustui;

import android.app.NativeActivity;
import android.app.UiModeManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.animation.ValueAnimator;
import android.text.format.DateFormat;
import android.util.SparseArray;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.accessibility.AccessibilityManager;
import android.widget.FrameLayout;
import android.window.BackEvent;
import android.window.OnBackAnimationCallback;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

/**
 * The window of a RustUI app.
 *
 * <p>It draws to a view rather than to the window itself, so that views of Android can be behind the picture, and the
 * keyboard and TalkBack have a view to talk to.
 */
public class RustUIActivity extends NativeActivity {
    private static final String STATE = "dev.rustui.state";
    private static final String ASKED = "dev.rustui.asked";
    private static final int ACTIVE = 0, INACTIVE = 1, BACKGROUND = 2;

    Screen screen;
    /** The views of Android, behind the picture. */
    NativeViews views;
    private int phase = INACTIVE;
    private byte[] restored;
    private OnBackInvokedCallback back;
    private boolean goesBack;
    private final SparseArray<Closure> waiting = new SparseArray<>();
    private int lastRequest = 100;
    private Closure started;
    /** What last brought the app forward, unless that was the user coming back to it. */
    private Intent arrived;
    private static boolean inFront;

    /** Whether the user has the app before them. */
    public static boolean isInFront() {
        return inFront;
    }

    @Override
    protected void onCreate(Bundle state) {
        restored = state == null ? null : state.getByteArray(STATE);
        boolean isOld = state != null || (getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
        arrived = isOld ? null : getIntent();
        super.onCreate(state);
        Window window = getWindow();
        window.takeSurface(null);
        window.takeInputQueue(null);
        window.setFormat(android.graphics.PixelFormat.TRANSLUCENT);
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
        } else {
            window.getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        if (Build.VERSION.SDK_INT >= 29) {
            window.setNavigationBarContrastEnforced(false);
        }
        screen = new Screen(this);
        views = new NativeViews(this);
        FrameLayout all = new FrameLayout(this);
        all.addView(views, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        all.addView(screen, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        addContentView(all, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        all.setOnApplyWindowInsetsListener((view, insets) -> {
            tellInsets(insets);
            return insets;
        });
        AccessibilityManager manager = getSystemService(AccessibilityManager.class);
        manager.addAccessibilityStateChangeListener(on -> tellSettings());
        manager.addTouchExplorationStateChangeListener(on -> tellSettings());
    }

    /** Called by Rust on this thread, once it can be told things. */
    void connect() {
        Native.ready = true;
        tellSettings();
        WindowInsets insets = getWindow().getDecorView().getRootWindowInsets();
        if (insets != null) {
            tellInsets(insets);
        }
        Native.phase(phase);
        tellUrl(arrived);
    }

    /** What the app looked like when the system ended it. */
    byte[] restored() {
        return restored;
    }

    private void tellInsets(WindowInsets insets) {
        if (!Native.ready) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 30) {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            int keyboard = insets.getInsets(WindowInsets.Type.ime()).bottom;
            Native.insets(bars.left, bars.top, bars.right, bars.bottom, keyboard);
            screen.keyboardIs(insets.isVisible(WindowInsets.Type.ime()));
            return;
        }
        int bottom = insets.getSystemWindowInsetBottom();
        int bar = Math.min(bottom, insets.getStableInsetBottom());
        Native.insets(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetRight(), bar,
                bottom > bar ? bottom : 0);
        screen.keyboardIs(bottom > bar);
    }

    private void tellSettings() {
        AccessibilityManager manager = getSystemService(AccessibilityManager.class);
        if (screen != null) {
            screen.access.listen(manager.isEnabled());
        }
        if (!Native.ready) {
            return;
        }
        Configuration now = getResources().getConfiguration();
        int flags = 0;
        flags |= (now.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES ? 1 : 0;
        flags |= ValueAnimator.areAnimatorsEnabled() ? 0 : 2;
        flags |= Build.VERSION.SDK_INT >= 31 && now.fontWeightAdjustment >= 100 && now.fontWeightAdjustment < 1000 ? 4 : 0;
        flags |= Build.VERSION.SDK_INT >= 34 && getSystemService(UiModeManager.class).getContrast() >= 0.5f ? 8 : 0;
        flags |= manager.isTouchExplorationEnabled() ? 16 : 0;
        flags |= DateFormat.is24HourFormat(this) ? 32 : 0;
        Native.settings(flags, now.fontScale, now.getLocales().toLanguageTags());
        Native.listening(manager.isEnabled());
    }

    private void tellPhase(int phase) {
        this.phase = phase;
        if (Native.ready) {
            Native.phase(phase);
        }
    }

    private void tellUrl(Intent intent) {
        if (Native.ready && intent != null && Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getData() != null) {
            Native.url(intent.getData().toString());
        }
    }

    /** Hands every intent that brings the app forward to a closure, beginning with the last one that did. */
    void followIntents(Closure closure) {
        started = closure;
        if (arrived != null) {
            closure.call("onIntent", arrived);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        arrived = intent;
        tellUrl(intent);
        if (started != null) {
            started.call("onIntent", intent);
        }
    }

    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        tellSettings();
    }

    @Override
    protected void onResume() {
        super.onResume();
        inFront = true;
        tellSettings();
        tellPhase(ACTIVE);
    }

    @Override
    protected void onPause() {
        inFront = false;
        tellPhase(INACTIVE);
        super.onPause();
    }

    @Override
    protected void onStop() {
        tellPhase(BACKGROUND);
        super.onStop();
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        if (Native.ready) {
            state.putByteArray(STATE, Native.state());
        }
    }

    /** Shows another activity, and hands its result code and intent to a closure. Returns the number of the request. */
    int start(Intent intent, Closure done) {
        startActivityForResult(intent, ++lastRequest);
        waiting.put(lastRequest, done);
        return lastRequest;
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        Closure done = waiting.get(request);
        if (done != null) {
            waiting.remove(request);
            done.call("onActivityResult", result, data);
        }
    }

    /** Whether the user has been asked for a permission. Android only knows whether they agreed. */
    boolean hasAskedFor(String permission) {
        return getSharedPreferences(ASKED, MODE_PRIVATE).getBoolean(permission, false);
    }

    /** Asks for permissions, and hands what the user said to a closure. */
    void ask(String[] permissions, Closure done) {
        SharedPreferences.Editor asked = getSharedPreferences(ASKED, MODE_PRIVATE).edit();
        for (String permission : permissions) {
            asked.putBoolean(permission, true);
        }
        asked.apply();
        waiting.put(++lastRequest, done);
        requestPermissions(permissions, lastRequest);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        Closure done = waiting.get(request);
        if (done != null) {
            waiting.remove(request);
            done.call("onRequestPermissionsResult", permissions, results);
        }
    }

    /** Dark symbols for a light app, and light ones for a dark app. */
    void showBars(boolean light) {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            int both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            decor.getWindowInsetsController().setSystemBarsAppearance(light ? both : 0, both);
            return;
        }
        int both = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        decor.setSystemUiVisibility(light ? decor.getSystemUiVisibility() | both : decor.getSystemUiVisibility() & ~both);
    }

    void startInput(int field, int inputType, int imeOptions, String now, int start, int end) {
        screen.startInput(field, inputType, imeOptions, now, start, end);
    }

    void stopInput() {
        screen.stopInput();
    }

    void setInput(int field, int serial, String now, int start, int end, int markedStart, int markedEnd) {
        screen.setInput(field, serial, now, start, end, markedStart, markedEnd);
    }

    void showNodes(int[] numbers, String[] texts, boolean newScreen, int target) {
        screen.access.show(numbers, texts, newScreen, target);
    }

    void say(String words) {
        screen.access.say(words);
    }

    void place(View[] all, float[] places) {
        views.place(all, places);
    }

    void decide(int touch, boolean android) {
        views.decide(touch, android);
    }

    void removeView(View view) {
        views.remove(view);
    }

    void feel(int what) {
        Services.feel(screen, what);
    }

    /** Whether going back does something in the app. If not, the system leaves the app. */
    void setGoesBack(boolean on) {
        if (on == goesBack) {
            return;
        }
        goesBack = on;
        if (Build.VERSION.SDK_INT < 33) {
            return;
        }
        if (back == null) {
            back = Build.VERSION.SDK_INT >= 34 ? new Back() : () -> Native.back(Back.INVOKED, 1, true);
        }
        if (on) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, back);
        } else {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(back);
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (goesBack) {
            Native.back(Back.INVOKED, 1, true);
        } else {
            moveTaskToBack(true);
        }
    }

    /** Passes on how far a swipe from the edge has come. */
    @android.annotation.TargetApi(34)
    private static final class Back implements OnBackAnimationCallback {
        static final int STARTED = 0, PROGRESSED = 1, CANCELLED = 2, INVOKED = 3;

        @Override
        public void onBackStarted(BackEvent event) {
            Native.back(STARTED, event.getProgress(), event.getSwipeEdge() == BackEvent.EDGE_LEFT);
        }

        @Override
        public void onBackProgressed(BackEvent event) {
            Native.back(PROGRESSED, event.getProgress(), event.getSwipeEdge() == BackEvent.EDGE_LEFT);
        }

        @Override
        public void onBackCancelled() {
            Native.back(CANCELLED, 0, true);
        }

        @Override
        public void onBackInvoked() {
            Native.back(INVOKED, 1, true);
        }
    }

    /** The event loop of Rust runs once in a process, so another window needs another process. */
    @Override
    protected void onDestroy() {
        super.onDestroy();
        android.os.Process.killProcess(android.os.Process.myPid());
    }
}
