package dev.rustui;

import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.view.accessibility.AccessibilityNodeProvider;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;

/** Shows TalkBack, Switch Access and UI tests what is in the picture. Rust sends all of it when it has changed. */
final class Access extends AccessibilityNodeProvider {
    /**
     * What Rust sends for each node: these numbers, and the texts below. The start and the end are those of the selected
     * text, or how far something is scrolled and how far it can be.
     */
    private static final int ID = 0, PARENT = 1, FLAGS = 2, LEFT = 3, TOP = 4, RIGHT = 5, BOTTOM = 6, START = 7, END = 8, ACTIONS = 9, NUMBERS = 10;
    private static final int LABEL = 0, VALUE = 1, HINT = 2, IDENTIFIER = 3, TEXTS = 4;

    static final int BUTTON = 1, HEADER = 1 << 1, SELECTED = 1 << 2, LINK = 1 << 3, SEARCH = 1 << 4, IMAGE = 1 << 5, TOGGLE = 1 << 15,
            DISABLED = 1 << 17, ELEMENT = 1 << 18, ADJUSTABLE = 1 << 19, ACTIVATABLE = 1 << 20, SCROLLS = 1 << 21, EXPANDED = 1 << 22,
            COLLAPSED = 1 << 23, FIELD = 1 << 24, EDITABLE = 1 << 25, SECURE = 1 << 26, IN_USE = 1 << 27, MULTILINE = 1 << 28, CHECKED = 1 << 29;

    static final int ACTIVATE = 0, INCREMENT = 1, DECREMENT = 2, FORWARD = 3, BACKWARD = 4, REVEAL = 5, FOCUS = 6, UNFOCUS = 7, CUSTOM = 8,
            SELECT = 9, SET_TEXT = 10, EXPAND = 11;

    private static final int FIRST_CUSTOM = 0x01000000;

    private final Screen screen;
    private boolean listening;
    private HashMap<Integer, Node> nodes = new LinkedHashMap<>();
    private ArrayList<Integer> top = new ArrayList<>();
    private int focused = -1;
    private int hovered = -1;

    private static final class Node {
        int[] numbers;
        String[] texts;
        final ArrayList<Integer> children = new ArrayList<>();

        boolean is(int flag) {
            return (numbers[FLAGS] & flag) != 0;
        }
    }

    Access(Screen screen) {
        this.screen = screen;
    }

    void listen(boolean on) {
        listening = on;
    }

    /** Takes what is on the screen now. {@code scrolled} are the nodes that have come to rest elsewhere, and {@code target} is where the app wants the focus to go, or -1. */
    void show(int[] numbers, String[] texts, boolean newScreen, int[] scrolled, int target) {
        HashMap<Integer, Node> all = new LinkedHashMap<>();
        ArrayList<Integer> outermost = new ArrayList<>();
        int number = 0, text = 0;
        while (number < numbers.length) {
            Node node = new Node();
            node.numbers = java.util.Arrays.copyOfRange(numbers, number, number + NUMBERS);
            int count = TEXTS + node.numbers[ACTIONS];
            node.texts = java.util.Arrays.copyOfRange(texts, text, text + count);
            number += NUMBERS;
            text += count;
            all.put(node.numbers[ID], node);
            Node parent = all.get(node.numbers[PARENT]);
            (parent == null ? outermost : parent.children).add(node.numbers[ID]);
        }
        nodes = all;
        top = outermost;
        if (!listening) {
            return;
        }
        if (!all.containsKey(focused)) {
            focused = -1;
        }
        AccessibilityEvent event = new AccessibilityEvent(
                newScreen ? AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED : AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED);
        event.setContentChangeTypes(newScreen ? AccessibilityEvent.CONTENT_CHANGE_TYPE_PANE_APPEARED : AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE);
        event.setPackageName(screen.getContext().getPackageName());
        event.setSource(screen);
        screen.getParent().requestSendAccessibilityEvent(screen, event);
        for (int id : scrolled) {
            tellScrolled(id);
        }
        if (target >= 0) {
            performAction(target, AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null);
        }
    }

    @SuppressWarnings("deprecation")
    void say(String words) {
        screen.announceForAccessibility(words);
    }

    @Override
    public AccessibilityNodeInfo createAccessibilityNodeInfo(int id) {
        if (id == HOST_VIEW_ID) {
            AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(screen);
            screen.onInitializeAccessibilityNodeInfo(info);
            for (int child : top) {
                info.addChild(screen, child);
            }
            return info;
        }
        Node node = nodes.get(id);
        return node == null ? null : describe(id, node);
    }

    private AccessibilityNodeInfo describe(int id, Node node) {
        AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(screen, id);
        info.setPackageName(screen.getContext().getPackageName());
        int parent = node.numbers[PARENT];
        if (parent < 0) {
            info.setParent(screen);
        } else {
            info.setParent(screen, parent);
        }
        for (int child : node.children) {
            info.addChild(screen, child);
        }
        int[] corner = new int[2];
        screen.getLocationOnScreen(corner);
        Rect area = area(node);
        info.setVisibleToUser(!area.isEmpty());
        info.setBoundsInParent(area);
        area.offset(corner[0], corner[1]);
        info.setBoundsInScreen(area);

        String label = node.texts[LABEL], value = node.texts[VALUE], hint = node.texts[HINT];
        boolean toggle = node.is(TOGGLE), adjustable = node.is(ADJUSTABLE);
        info.setClassName(node.is(FIELD) ? "android.widget.EditText" : toggle ? "android.widget.Switch" : adjustable ? "android.widget.SeekBar"
                : node.is(SCROLLS) ? "android.widget.ScrollView"
                : !node.is(ELEMENT) ? "android.view.ViewGroup" : node.is(BUTTON) ? "android.widget.Button"
                : node.is(IMAGE) ? "android.widget.ImageView" : "android.widget.TextView");
        if (!node.texts[IDENTIFIER].isEmpty()) {
            info.setViewIdResourceName(screen.getContext().getPackageName() + ":id/" + node.texts[IDENTIFIER]);
        }
        info.setEnabled(!node.is(DISABLED));
        info.setSelected(node.is(SELECTED));
        info.setFocusable(node.is(ELEMENT));
        info.setAccessibilityFocused(focused == id);
        info.addAction(focused == id ? AccessibilityAction.ACTION_CLEAR_ACCESSIBILITY_FOCUS : AccessibilityAction.ACTION_ACCESSIBILITY_FOCUS);
        info.addAction(AccessibilityAction.ACTION_SHOW_ON_SCREEN);
        if (Build.VERSION.SDK_INT >= 28) {
            info.setHeading(node.is(HEADER));
            info.setScreenReaderFocusable(node.is(ELEMENT));
        }

        if (node.is(FIELD)) {
            info.setText(value);
            info.setHintText(label);
            info.setShowingHintText(value.isEmpty());
            info.setEditable(node.is(EDITABLE));
            info.setPassword(node.is(SECURE));
            info.setMultiLine(node.is(MULTILINE));
            info.setFocused(node.is(IN_USE));
            if (node.is(IN_USE)) {
                info.setTextSelection(node.numbers[START], node.numbers[END]);
                info.addAction(AccessibilityAction.ACTION_SET_SELECTION);
            }
            if (node.is(EDITABLE)) {
                info.addAction(AccessibilityAction.ACTION_SET_TEXT);
            }
        } else if (node.is(ELEMENT) || !label.isEmpty()) {
            if (node.is(BUTTON) || node.is(IMAGE) || toggle || adjustable || !node.is(ELEMENT)) {
                info.setContentDescription(label);
            } else {
                info.setText(label);
            }
        }
        if (toggle) {
            info.setCheckable(true);
            info.setChecked(node.is(CHECKED));
        } else if (!node.is(FIELD) && !value.isEmpty()) {
            if (Build.VERSION.SDK_INT >= 30) {
                info.setStateDescription(value);
            } else {
                info.setContentDescription(label + ", " + value);
            }
        }
        if (Build.VERSION.SDK_INT >= 28 && !hint.isEmpty()) {
            info.setTooltipText(hint);
        }
        if (node.is(ACTIVATABLE) || node.is(BUTTON) || node.is(LINK) || node.is(FIELD) || toggle) {
            info.setClickable(true);
            info.addAction(AccessibilityAction.ACTION_CLICK);
        }
        info.setScrollable(node.is(SCROLLS) && node.numbers[END] > 0);
        if (adjustable || node.is(SCROLLS) && node.numbers[START] < node.numbers[END]) {
            info.addAction(AccessibilityAction.ACTION_SCROLL_FORWARD);
        }
        if (adjustable || node.is(SCROLLS) && node.numbers[START] > 0) {
            info.addAction(AccessibilityAction.ACTION_SCROLL_BACKWARD);
        }
        if (node.is(EXPANDED)) {
            info.addAction(AccessibilityAction.ACTION_COLLAPSE);
        } else if (node.is(COLLAPSED)) {
            info.addAction(AccessibilityAction.ACTION_EXPAND);
        }
        for (int i = 0; i < node.numbers[ACTIONS]; i++) {
            info.addAction(new AccessibilityAction(FIRST_CUSTOM + i, node.texts[TEXTS + i]));
        }
        return info;
    }

    private static Rect area(Node node) {
        int[] n = node.numbers;
        return new Rect(n[LEFT], n[TOP], Math.max(n[LEFT], n[RIGHT]), Math.max(n[TOP], n[BOTTOM]));
    }

    @Override
    public AccessibilityNodeInfo findFocus(int kind) {
        if (kind == AccessibilityNodeInfo.FOCUS_ACCESSIBILITY) {
            return focused < 0 ? null : createAccessibilityNodeInfo(focused);
        }
        for (HashMap.Entry<Integer, Node> each : nodes.entrySet()) {
            if (each.getValue().is(IN_USE)) {
                return createAccessibilityNodeInfo(each.getKey());
            }
        }
        return null;
    }

    @Override
    public java.util.List<AccessibilityNodeInfo> findAccessibilityNodeInfosByText(String text, int under) {
        ArrayList<AccessibilityNodeInfo> found = new ArrayList<>();
        for (HashMap.Entry<Integer, Node> each : nodes.entrySet()) {
            String[] texts = each.getValue().texts;
            if ((texts[LABEL] + " " + texts[VALUE]).toLowerCase().contains(text.toLowerCase())) {
                found.add(createAccessibilityNodeInfo(each.getKey()));
            }
        }
        return found;
    }

    @Override
    public boolean performAction(int id, int action, Bundle arguments) {
        if (id == HOST_VIEW_ID) {
            return screen.performAccessibilityAction(action, arguments);
        }
        Node node = nodes.get(id);
        if (node == null || !Native.ready) {
            return false;
        }
        if (action >= FIRST_CUSTOM && action < FIRST_CUSTOM + node.numbers[ACTIONS]) {
            return perform(id, CUSTOM, action - FIRST_CUSTOM);
        }
        if (action == AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS) {
            if (focused == id) {
                return false;
            }
            if (focused >= 0) {
                clear(focused);
            }
            focused = id;
            screen.invalidate();
            tell(id, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED);
            return perform(id, FOCUS, 0);
        }
        if (action == AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS) {
            if (focused != id) {
                return false;
            }
            clear(id);
            return true;
        }
        if (action == AccessibilityNodeInfo.ACTION_CLICK) {
            tell(id, AccessibilityEvent.TYPE_VIEW_CLICKED);
            return perform(id, ACTIVATE, 0);
        }
        if (action == AccessibilityNodeInfo.ACTION_SCROLL_FORWARD) {
            return perform(id, node.is(ADJUSTABLE) ? INCREMENT : FORWARD, 0);
        }
        if (action == AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD) {
            return perform(id, node.is(ADJUSTABLE) ? DECREMENT : BACKWARD, 0);
        }
        if (action == AccessibilityNodeInfo.ACTION_EXPAND || action == AccessibilityNodeInfo.ACTION_COLLAPSE) {
            return perform(id, EXPAND, 0);
        }
        if (action == AccessibilityAction.ACTION_SHOW_ON_SCREEN.getId()) {
            return perform(id, REVEAL, 0);
        }
        if (action == AccessibilityNodeInfo.ACTION_SET_SELECTION && arguments != null) {
            screen.select(arguments.getInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, 0),
                    arguments.getInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, 0));
            return true;
        }
        if (action == AccessibilityNodeInfo.ACTION_SET_TEXT && arguments != null) {
            CharSequence text = arguments.getCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE);
            Native.write(id, text == null ? "" : text.toString());
            return true;
        }
        return false;
    }

    private static boolean perform(int id, int action, int argument) {
        Native.perform(id, action, argument);
        return true;
    }

    private void clear(int id) {
        focused = -1;
        tell(id, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED);
        perform(id, UNFOCUS, 0);
    }

    private void tell(int id, int type) {
        Node node = nodes.get(id);
        if (!listening || node == null) {
            return;
        }
        AccessibilityEvent event = new AccessibilityEvent(type);
        event.setPackageName(screen.getContext().getPackageName());
        event.setEnabled(!node.is(DISABLED));
        event.setChecked(node.is(CHECKED));
        event.getText().add(node.texts[LABEL]);
        event.setSource(screen, id);
        screen.getParent().requestSendAccessibilityEvent(screen, event);
    }

    private void tellScrolled(int id) {
        Node node = nodes.get(id);
        if (node == null) {
            return;
        }
        AccessibilityEvent event = new AccessibilityEvent(AccessibilityEvent.TYPE_VIEW_SCROLLED);
        event.setPackageName(screen.getContext().getPackageName());
        event.setScrollable(true);
        event.setScrollY(node.numbers[START]);
        event.setMaxScrollY(node.numbers[END]);
        event.setSource(screen, id);
        screen.getParent().requestSendAccessibilityEvent(screen, event);
    }

    /** What a finger comes across while TalkBack is on. */
    boolean hover(MotionEvent event) {
        if (!listening) {
            return false;
        }
        int found = -1;
        long smallest = Long.MAX_VALUE;
        if (event.getActionMasked() != MotionEvent.ACTION_HOVER_EXIT) {
            for (HashMap.Entry<Integer, Node> each : nodes.entrySet()) {
                Rect area = area(each.getValue());
                long size = (long) area.width() * area.height();
                if (each.getValue().is(ELEMENT) && size <= smallest && area.contains((int) event.getX(), (int) event.getY())) {
                    found = each.getKey();
                    smallest = size;
                }
            }
        }
        if (found != hovered) {
            int before = hovered;
            hovered = found;
            if (found >= 0) {
                tell(found, AccessibilityEvent.TYPE_VIEW_HOVER_ENTER);
            }
            if (before >= 0) {
                tell(before, AccessibilityEvent.TYPE_VIEW_HOVER_EXIT);
            }
        }
        return true;
    }
}
