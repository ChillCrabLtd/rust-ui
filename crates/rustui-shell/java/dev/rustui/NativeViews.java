package dev.rustui;

import android.view.MotionEvent;
import android.view.View;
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
                android.graphics.Rect area = new android.graphics.Rect();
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
            dispatchTouchEvent(event);
        }
        return owner == ANDROID;
    }

    /** Called by Rust on this thread, with the number of the touch. */
    void decide(int touch, boolean android) {
        if (touch != this.touch || owner != UNDECIDED) {
            return;
        }
        owner = android ? ANDROID : RUST;
        for (MotionEvent event : undecided) {
            if (android) {
                dispatchTouchEvent(event);
            } else {
                activity.screen.pass(event);
            }
            event.recycle();
        }
        undecided.clear();
    }
}
