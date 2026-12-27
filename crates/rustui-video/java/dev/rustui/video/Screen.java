package dev.rustui.video;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.SurfaceTexture;
import android.graphics.drawable.GradientDrawable;
import android.text.format.DateUtils;
import android.view.Gravity;
import android.view.Surface;
import android.view.TextureView;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import android.widget.TextView;

/** Shows a player, with controls that come when it is tapped. */
final class Screen extends FrameLayout implements TextureView.SurfaceTextureListener, SeekBar.OnSeekBarChangeListener, Player.Watcher {
    private static final long SHOWN = 3000, STEP = 250, FADE = 200;
    private static final int SHADE = 0x59000000, BUTTON = 64, MARGIN = 12, TEXT = 13;
    private static final int PARTS = 1000;

    private final TextureView picture;
    private final FrameLayout controls;
    private final ImageButton button;
    private final ProgressBar loading;
    private final SeekBar bar;
    private final TextView time, length;
    private final Runnable hide = () -> showControls(false);
    private final Runnable step = this::step;
    private Player player;
    private boolean dragging;

    Screen(Context context, Player player) {
        super(context);
        this.player = player;
        setBackgroundColor(Color.BLACK);
        picture = new TextureView(context);
        picture.setSurfaceTextureListener(this);
        addView(picture, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));

        controls = new FrameLayout(context);
        controls.setBackgroundColor(SHADE);
        button = new ImageButton(context);
        GradientDrawable circle = new GradientDrawable();
        circle.setShape(GradientDrawable.OVAL);
        circle.setColor(SHADE);
        button.setBackground(circle);
        button.setColorFilter(Color.WHITE);
        button.setOnClickListener(v -> toggle());
        controls.addView(button, new LayoutParams(pixels(BUTTON), pixels(BUTTON), Gravity.CENTER));

        LinearLayout row = new LinearLayout(context);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(pixels(MARGIN), 0, pixels(MARGIN), pixels(MARGIN) / 2);
        time = label(context);
        length = label(context);
        bar = new SeekBar(context);
        bar.setMax(PARTS);
        bar.setProgressTintList(ColorStateList.valueOf(Color.WHITE));
        bar.setThumbTintList(ColorStateList.valueOf(Color.WHITE));
        bar.setOnSeekBarChangeListener(this);
        row.addView(time);
        row.addView(bar, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1));
        row.addView(length);
        controls.addView(row, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT, Gravity.BOTTOM));
        addView(controls, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));

        loading = new ProgressBar(context);
        loading.setIndeterminateTintList(ColorStateList.valueOf(Color.WHITE));
        addView(loading, new LayoutParams(pixels(BUTTON) * 3 / 4, pixels(BUTTON) * 3 / 4, Gravity.CENTER));
        setOnClickListener(v -> showControls(controls.getVisibility() != VISIBLE));
        changed();
    }

    /** Another player for the same place. */
    void setPlayer(Player other) {
        if (other == player) {
            return;
        }
        player.hide(this);
        player = other;
        if (picture.isAvailable()) {
            player.show(new Surface(picture.getSurfaceTexture()), this);
        }
        changed();
    }

    /** Leaves the player, which another view may show next. */
    void end() {
        removeCallbacks(hide);
        removeCallbacks(step);
        player.hide(this);
    }

    private TextView label(Context context) {
        TextView label = new TextView(context);
        label.setTextColor(Color.WHITE);
        label.setTextSize(TEXT);
        label.setFontFeatureSettings("tnum");
        return label;
    }

    private int pixels(int points) {
        return Math.round(points * getResources().getDisplayMetrics().density);
    }

    private void toggle() {
        if (player.isPlaying()) {
            player.pause();
        } else {
            player.play();
        }
        showControls(true);
    }

    private void showControls(boolean on) {
        removeCallbacks(hide);
        controls.animate().cancel();
        if (on) {
            controls.setVisibility(VISIBLE);
            controls.animate().alpha(1).setDuration(FADE);
        } else {
            controls.animate().alpha(0).setDuration(FADE).withEndAction(() -> controls.setVisibility(INVISIBLE));
        }
        if (on && player.isPlaying() && !dragging) {
            postDelayed(hide, SHOWN);
        }
        step();
    }

    @Override
    public void changed() {
        boolean plays = player.isPlaying();
        button.setImageResource(player.hasFailed() ? android.R.drawable.ic_dialog_alert
                : plays ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play);
        button.setContentDescription(player.hasFailed() ? "This cannot be played" : plays ? "Pause" : "Play");
        button.setEnabled(!player.hasFailed());
        boolean waits = player.isLoading();
        loading.setVisibility(waits ? VISIBLE : GONE);
        button.setVisibility(waits ? INVISIBLE : VISIBLE);
        fit();
        showControls(controls.getVisibility() == VISIBLE);
    }

    /** Shows where the film is, for as long as that can be seen. */
    private void step() {
        removeCallbacks(step);
        double now = player.time(), end = player.length();
        if (!dragging) {
            bar.setProgress(end > 0 ? (int) (PARTS * now / end) : 0);
            time.setText(DateUtils.formatElapsedTime((long) now));
        }
        bar.setVisibility(end > 0 ? VISIBLE : INVISIBLE);
        length.setText(end > 0 ? DateUtils.formatElapsedTime((long) end) : "");
        if (controls.getVisibility() == VISIBLE && player.isPlaying()) {
            postDelayed(step, STEP);
        }
    }

    /** Keeps the shape of the film, which otherwise fills the view. */
    private void fit() {
        float width = getWidth(), height = getHeight();
        if (width == 0 || height == 0 || player.width() == 0 || player.height() == 0) {
            return;
        }
        float scale = Math.min(width / player.width(), height / player.height());
        Matrix matrix = new Matrix();
        matrix.setScale(player.width() * scale / width, player.height() * scale / height, width / 2, height / 2);
        picture.setTransform(matrix);
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        fit();
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture texture, int width, int height) {
        player.show(new Surface(texture), this);
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture texture, int width, int height) {}

    @Override
    public boolean onSurfaceTextureDestroyed(SurfaceTexture texture) {
        player.hide(this);
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture texture) {}

    @Override
    public void onProgressChanged(SeekBar bar, int part, boolean byUser) {
        if (byUser) {
            time.setText(DateUtils.formatElapsedTime((long) (player.length() * part / PARTS)));
        }
    }

    @Override
    public void onStartTrackingTouch(SeekBar bar) {
        dragging = true;
        removeCallbacks(hide);
    }

    @Override
    public void onStopTrackingTouch(SeekBar bar) {
        dragging = false;
        player.seek(player.length() * bar.getProgress() / PARTS);
        showControls(true);
    }
}
