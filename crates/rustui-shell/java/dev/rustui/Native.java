package dev.rustui;

/** What Rust does when Android has something to say. Registered before {@link #ready} is set. */
final class Native {
    static volatile boolean ready;

    static native Object call(long closure, String method, Object[] arguments);
    static native void free(long closure);

    static native void touch(int phase, int finger, float x, float y, long age);
    static native void hover(float x, float y, boolean inside);
    static native void wheel(float x, float y, float dx, float dy);
    static native void key(int code, int character, int plain, int modifiers);
    static native void choose(int touch, float x, float y);

    static native void edited(int field, int serial, String text, int start, int end, int markedStart, int markedEnd);
    static native void dismissed();
    static native void submit();
    static native void command(int which);

    static native void insets(int left, int top, int right, int bottom, int keyboard);
    static native void settings(int flags, float fontScale, String languages);
    static native void phase(int phase);
    static native void url(String url);
    static native void back(int phase, float progress, boolean fromLeft);
    static native byte[] state();

    static native void listening(boolean on);
    static native void perform(int id, int action, int argument);
    static native void write(int id, String text);

    private Native() {}
}
