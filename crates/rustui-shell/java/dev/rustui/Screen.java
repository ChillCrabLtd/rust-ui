package dev.rustui;

import android.graphics.PixelFormat;
import android.icu.text.BreakIterator;
import android.os.SystemClock;
import android.text.Selection;
import android.text.SpannableStringBuilder;
import android.view.InputDevice;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/** What Rust draws to, and what touches, keys and the keyboard go to. */
final class Screen extends SurfaceView implements SurfaceHolder.Callback2 {
    private static final int DOWN = 0, MOVE = 1, UP = 2, CANCEL = 3;

    private final RustUIActivity activity;
    final Access access;
    private int combining;

    /** The text of the field in use, as the keyboard knows it; null without one. */
    private SpannableStringBuilder text;
    private int inputType;
    private int imeOptions;
    /** Counts what the keyboard has done, so that what Rust says about older text is not taken for newer. */
    private int serial;
    /** How long the keyboard may be gone while it changes for another field. */
    private static final long CHANGING = 400;
    private boolean keyboard;
    private final Runnable gone = () -> {
        if (text != null && !keyboard) {
            Native.dismissed();
        }
    };
    private int field;
    /** What Rust knows of the text, its selection and what is being composed. */
    private String told;

    Screen(RustUIActivity activity) {
        super(activity);
        this.activity = activity;
        access = new Access(this);
        setZOrderOnTop(true);
        getHolder().setFormat(PixelFormat.TRANSLUCENT);
        getHolder().addCallback(this);
        setFocusable(true);
        setFocusableInTouchMode(true);
        setDefaultFocusHighlightEnabled(false);
        requestFocus();
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        activity.surfaceCreated(holder);
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        activity.surfaceChanged(holder, format, width, height);
    }

    @Override
    public void surfaceRedrawNeeded(SurfaceHolder holder) {
        activity.surfaceRedrawNeeded(holder);
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        activity.surfaceDestroyed(holder);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (!Native.ready) {
            return true;
        }
        if (activity.views.takes(event)) {
            return true;
        }
        pass(event);
        return true;
    }

    /** Hands a touch to Rust. */
    void pass(MotionEvent event) {
        long age = SystemClock.uptimeMillis() - event.getEventTime();
        int at = event.getActionIndex();
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                requestUnbufferedDispatch(event);
                Native.touch(DOWN, event.getPointerId(at), event.getX(at), event.getY(at), age);
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                Native.touch(DOWN, event.getPointerId(at), event.getX(at), event.getY(at), age);
                break;
            case MotionEvent.ACTION_MOVE:
                for (int i = 0; i < event.getPointerCount(); i++) {
                    Native.touch(MOVE, event.getPointerId(i), event.getX(i), event.getY(i), age);
                }
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP:
                Native.touch(UP, event.getPointerId(at), event.getX(at), event.getY(at), age);
                break;
            case MotionEvent.ACTION_CANCEL:
                for (int i = 0; i < event.getPointerCount(); i++) {
                    Native.touch(CANCEL, event.getPointerId(i), 0, 0, age);
                }
                break;
            default:
        }
    }

    /** Has Rust forget about a finger. */
    void cancel(int finger) {
        Native.touch(CANCEL, finger, 0, 0, 0);
    }

    @Override
    public boolean onHoverEvent(MotionEvent event) {
        if (Native.ready) {
            Native.hover(event.getX(), event.getY(), event.getActionMasked() != MotionEvent.ACTION_HOVER_EXIT);
        }
        return true;
    }

    @Override
    protected boolean dispatchHoverEvent(MotionEvent event) {
        return access.hover(event) || super.dispatchHoverEvent(event);
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if (Native.ready && event.getActionMasked() == MotionEvent.ACTION_SCROLL && event.isFromSource(InputDevice.SOURCE_CLASS_POINTER)) {
            Native.wheel(event.getX(), event.getY(), -event.getAxisValue(MotionEvent.AXIS_HSCROLL), event.getAxisValue(MotionEvent.AXIS_VSCROLL));
            return true;
        }
        return super.onGenericMotionEvent(event);
    }

    @Override
    public AccessibilityNodeProvider getAccessibilityNodeProvider() {
        return access;
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (!Native.ready || event.isSystem() || code == KeyEvent.KEYCODE_BACK) {
            return super.onKeyDown(code, event);
        }
        int character = event.getUnicodeChar(event.getMetaState() & ~KeyEvent.META_CTRL_MASK);
        if ((character & KeyCharacterMap.COMBINING_ACCENT) != 0) {
            combining = character & KeyCharacterMap.COMBINING_ACCENT_MASK;
            return true;
        }
        if (combining != 0 && character != 0) {
            int both = KeyCharacterMap.getDeadChar(combining, character);
            character = both == 0 ? character : both;
            combining = 0;
        }
        if (text != null && !event.isCtrlPressed() && !event.isMetaPressed() && write(code, character)) {
            return true;
        }
        Native.key(code, character, event.getUnicodeChar(0), event.getMetaState());
        return true;
    }

    /** Does what a key does to the text here, in order with what the input method does. Other keys are for Rust. */
    private boolean write(int code, int character) {
        if (code == KeyEvent.KEYCODE_DEL || code == KeyEvent.KEYCODE_FORWARD_DEL) {
            int start = Selection.getSelectionStart(text), end = Selection.getSelectionEnd(text);
            if (start == end) {
                BreakIterator characters = BreakIterator.getCharacterInstance();
                characters.setText(text.toString());
                int other = code == KeyEvent.KEYCODE_DEL ? characters.preceding(start) : characters.following(end);
                if (other == BreakIterator.DONE) {
                    return true;
                }
                start = Math.min(start, other);
                end = Math.max(end, other);
            }
            Keyboard keyboard = new Keyboard();
            text.delete(Math.min(start, end), Math.max(start, end));
            return keyboard.tell(true);
        }
        if (character == 0 || code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER || code == KeyEvent.KEYCODE_TAB) {
            return false;
        }
        return new Keyboard().commitText(new String(Character.toChars(character)), 1);
    }

    @Override
    @SuppressWarnings("deprecation")
    public boolean onKeyMultiple(int code, int count, KeyEvent event) {
        if (code == KeyEvent.KEYCODE_UNKNOWN && event.getCharacters() != null && text != null) {
            new Keyboard().commitText(event.getCharacters(), 1);
            return true;
        }
        return super.onKeyMultiple(code, count, event);
    }

    /** Brings up the keyboard for a field. Called on this thread, as are the next two. */
    void startInput(int field, int inputType, int imeOptions, String now, int start, int end) {
        this.field = field;
        this.inputType = inputType;
        this.imeOptions = imeOptions;
        text = new SpannableStringBuilder(now);
        Selection.setSelection(text, start, end);
        told = start + " " + end + " -1 -1 " + now;
        requestFocus();
        manager().restartInput(this);
        manager().showSoftInput(this, 0);
    }

    void stopInput() {
        text = null;
        manager().hideSoftInputFromWindow(getWindowToken(), 0);
        manager().restartInput(this);
    }

    /** What Rust made of the text, or did to it by itself, as far as it knew what the keyboard had done. */
    void setInput(int field, int serial, String now, int start, int end, int markedStart, int markedEnd) {
        if (text == null || field != this.field || serial != this.serial) {
            return;
        }
        boolean same = now.contentEquals(text);
        if (!same) {
            text.replace(0, text.length(), now);
        }
        BaseInputConnection.removeComposingSpans(text);
        Selection.setSelection(text, start, end);
        if (markedStart >= 0) {
            new Keyboard().mark(markedStart, markedEnd);
        }
        told = start + " " + end + " " + markedStart + " " + markedEnd + " " + now;
        manager().updateSelection(this, start, end, markedStart, markedEnd);
        if (!same) {
            manager().restartInput(this);
        }
    }

    void select(int start, int end) {
        if (text != null) {
            new Keyboard().setSelection(start, end);
        }
    }

    /** Follows whether the keyboard is there. When the user puts it away, the field is no longer in use. */
    void keyboardIs(boolean shown) {
        if (shown != keyboard) {
            keyboard = shown;
            removeCallbacks(gone);
            if (!shown) {
                postDelayed(gone, CHANGING);
            }
        }
    }

    private InputMethodManager manager() {
        return activity.getSystemService(InputMethodManager.class);
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return text != null;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        if (text == null) {
            return null;
        }
        info.inputType = inputType;
        info.imeOptions = imeOptions | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
        info.initialSelStart = Selection.getSelectionStart(text);
        info.initialSelEnd = Selection.getSelectionEnd(text);
        info.initialCapsMode = android.text.TextUtils.getCapsMode(text, info.initialSelStart, inputType);
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            info.setInitialSurroundingText(text);
        }
        return new Keyboard();
    }

    /** What an input method writes to. Each change goes to Rust as the whole text. */
    private final class Keyboard extends BaseInputConnection {
        private int batches;

        Keyboard() {
            super(Screen.this, true);
        }

        @Override
        public android.text.Editable getEditable() {
            return text == null ? new SpannableStringBuilder() : text;
        }

        void mark(int start, int end) {
            super.setComposingRegion(start, end);
        }

        private boolean tell(boolean done) {
            if (batches == 0 && text != null) {
                int start = Selection.getSelectionStart(text), end = Selection.getSelectionEnd(text);
                int markedStart = getComposingSpanStart(text), markedEnd = getComposingSpanEnd(text);
                String state = start + " " + end + " " + markedStart + " " + markedEnd + " " + text;
                if (state.equals(told)) {
                    return done;
                }
                told = state;
                Native.edited(field, ++serial, text.toString(), start, end, markedStart, markedEnd);
                manager().updateSelection(Screen.this, start, end, markedStart, markedEnd);
            }
            return done;
        }

        @Override
        public boolean beginBatchEdit() {
            batches++;
            return true;
        }

        @Override
        public boolean endBatchEdit() {
            batches = Math.max(0, batches - 1);
            tell(true);
            return batches > 0;
        }

        @Override
        public boolean commitText(CharSequence typed, int caret) {
            boolean single = (inputType & EditorInfo.TYPE_TEXT_FLAG_MULTI_LINE) == 0;
            if (single && typed.length() == 1 && typed.charAt(0) == '\n') {
                Native.submit();
                return true;
            }
            beginBatchEdit();
            boolean done = super.commitText(typed, caret);
            endBatchEdit();
            return done;
        }

        @Override
        public boolean setComposingText(CharSequence typed, int caret) {
            beginBatchEdit();
            boolean done = super.setComposingText(typed, caret);
            endBatchEdit();
            return done;
        }

        @Override
        public boolean setComposingRegion(int start, int end) {
            return tell(super.setComposingRegion(start, end));
        }

        @Override
        public boolean finishComposingText() {
            boolean had = text != null && getComposingSpanStart(text) >= 0;
            boolean done = super.finishComposingText();
            return had ? tell(done) : done;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            return tell(super.deleteSurroundingText(before, after));
        }

        @Override
        public boolean deleteSurroundingTextInCodePoints(int before, int after) {
            return tell(super.deleteSurroundingTextInCodePoints(before, after));
        }

        @Override
        public boolean setSelection(int start, int end) {
            return tell(super.setSelection(start, end));
        }

        @Override
        public boolean performEditorAction(int action) {
            Native.submit();
            return true;
        }

        @Override
        public boolean performContextMenuAction(int id) {
            int which = id == android.R.id.cut ? 0 : id == android.R.id.copy ? 1 : id == android.R.id.paste || id == android.R.id.pasteAsPlainText ? 2
                    : id == android.R.id.selectAll ? 3 : id == android.R.id.undo ? 4 : id == android.R.id.redo ? 5 : -1;
            if (which < 0) {
                return false;
            }
            Native.command(which);
            return true;
        }
    }
}
