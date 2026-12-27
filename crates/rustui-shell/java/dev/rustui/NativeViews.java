package dev.rustui;

import android.graphics.Rect;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import java.util.ArrayList;

/** Holds views of Android where the layout of RustUI wants them, behind the picture, which has holes for them. */
final class NativeViews extends FrameLayout {
    private static final int UNDECIDED = 0, RUST = 1, ANDROID = 2;

    private final RustUIActivity activity;
    private final ArrayList<View> shown = new ArrayList<>();
    /** Whom the touch that is going on belongs to, and what has happened of it until that is known. */
    private int owner = RUST;
    private int touch;
    private final ArrayList<MotionEvent> undecided = new ArrayList<>();
    /**
     * Whether Rust also hears of a touch on a view, so that what the view is in can scroll, and whether it has been told of
     * movement.
     */
    private boolean followed, moving;
    private int finger;
    private float startX, startY;
    /** How much further than Android usually waits a finger has to move, as the view under it goes first. */
    private static final float PATIENCE = 1.5f;

    NativeViews(RustUIActivity activity) {
        super(activity);
        this.activity = activity;
        setVisibility(GONE);
    }

    /**
     * Moves views to where they are in this frame. For each there are a width and a height in pixels and the six numbers of
     * a transformation: a, b, c, d, x, y.
     */
    void place(View[] views, float[] places) {
        setVisibility(views.length == 0 ? GONE : VISIBLE);
        for (View old : shown) {
            boolean stays = false;
            for (View view : views) {
                stays |= view == old;
            }
            if (!stays) {
                old.setVisibility(INVISIBLE);
            }
        }
        shown.clear();
        for (int i = 0; i < views.length; i++) {
            View view = views[i];
            int width = Math.round(places[8 * i]), height = Math.round(places[8 * i + 1]);
            if (view.getParent() != this) {
                if (view.getParent() instanceof ViewGroup) {
                    ((ViewGroup) view.getParent()).removeView(view);
                }
                addView(view, new LayoutParams(width, height));
            }
            LayoutParams size = (LayoutParams) view.getLayoutParams();
            if (size.width != width || size.height != height) {
                size.width = width;
                size.height = height;
                view.setLayoutParams(size);
            }
            float a = places[8 * i + 2], b = places[8 * i + 3];
            float c = places[8 * i + 4], d = places[8 * i + 5];
            view.setPivotX(0);
            view.setPivotY(0);
            view.setRotation((float) Math.toDegrees(Math.atan2(b, a)));
            view.setScaleX((float) Math.hypot(a, b));
            view.setScaleY((float) Math.hypot(c, d));
            view.setTranslationX(places[8 * i + 6]);
            view.setTranslationY(places[8 * i + 7]);
            view.setVisibility(VISIBLE);
            shown.add(view);
        }
    }

    /** Takes a view away for good. */
    void remove(View view) {
        shown.remove(view);
        removeView(view);
    }

    /** Whether a touch is for a view, or may be: Rust knows what is in front, and says so with {@link #decide}. */
    boolean takes(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            touch++;
            undecided.clear();
            owner = RUST;
            for (View view : shown) {
                Rect area = new Rect();
                view.getHitRect(area);
                if (area.contains((int) event.getX(), (int) event.getY())) {
                    owner = UNDECIDED;
                }
            }
            if (owner == UNDECIDED) {
                Native.choose(touch, event.getX(), event.getY());
            }
        }
        if (owner == UNDECIDED) {
            undecided.add(MotionEvent.obtain(event));
            return true;
        }
        if (owner == ANDROID) {
            forward(event);
            return true;
        }
        return false;
    }

    /** Gives a touch to the view under it, and to Rust as long as the view has no use for the movement itself. */
    private void forward(MotionEvent event) {
        int action = event.getActionMasked();
        if (action == MotionEvent.ACTION_DOWN) {
            followed = true;
            moving = false;
            finger = event.getPointerId(0);
            startX = event.getX();
            startY = event.getY();
        }
        dispatchTouchEvent(event);
        if (!followed) {
            return;
        }
        if (action == MotionEvent.ACTION_POINTER_DOWN) {
            unfollow();
        } else if (action != MotionEvent.ACTION_MOVE) {
            activity.screen.pass(event);
        } else if (moving || moves(event)) {
            moving = true;
            activity.screen.pass(event);
        }
    }

    /** Whether a finger has moved so far that it is not a tap, and in a way that the view under it does not scroll. */
    private boolean moves(MotionEvent event) {
        float x = event.getX() - startX, y = event.getY() - startY;
        if (Math.hypot(x, y) < PATIENCE * ViewConfiguration.get(activity).getScaledTouchSlop()) {
            return false;
        }
        boolean sideways = Math.abs(x) > Math.abs(y);
        if (scrolls(this, startX, startY, sideways, (sideways ? x : y) < 0 ? 1 : -1)) {
            unfollow();
        }
        return followed;
    }

    private static boolean scrolls(ViewGroup group, float x, float y, boolean sideways, int direction) {
        for (int i = 0; i < group.getChildCount(); i++) {
            View view = group.getChildAt(i);
            Rect area = new Rect();
            view.getHitRect(area);
            if (view.getVisibility() != VISIBLE || !area.contains((int) x, (int) y)) {
                continue;
            }
            if (sideways ? view.canScrollHorizontally(direction) : view.canScrollVertically(direction)) {
                return true;
            }
            float insideX = x - area.left + view.getScrollX(), insideY = y - area.top + view.getScrollY();
            if (view instanceof ViewGroup && scrolls((ViewGroup) view, insideX, insideY, sideways, direction)) {
                return true;
            }
        }
        return false;
    }

    private void unfollow() {
        followed = false;
        activity.screen.cancel(finger);
    }

    /** Views say this once they follow a finger. */
    @Override
    public void requestDisallowInterceptTouchEvent(boolean disallow) {
        super.requestDisallowInterceptTouchEvent(disallow);
        if (disallow && followed) {
            unfollow();
        }
    }

    /** Has views wait until it is clear that a finger does not scroll. */
    @Override
    public boolean shouldDelayChildPressedState() {
        return true;
    }

    /** Called by Rust when something that the view is in scrolls with the finger. */
    void steal(int touch) {
        if (touch == this.touch && owner == ANDROID && followed) {
            owner = RUST;
            long now = SystemClock.uptimeMillis();
            MotionEvent end = MotionEvent.obtain(now, now, MotionEvent.ACTION_CANCEL, startX, startY, 0);
            dispatchTouchEvent(end);
            end.recycle();
        }
    }

    /** Called by Rust on this thread, with the number of the touch. */
    void decide(int touch, boolean android) {
        if (touch != this.touch || owner != UNDECIDED) {
            return;
        }
        owner = android ? ANDROID : RUST;
        for (MotionEvent event : undecided) {
            if (owner == ANDROID) {
                forward(event);
            } else {
                activity.screen.pass(event);
            }
            event.recycle();
        }
        undecided.clear();
    }
}
