package dev.rustui.video;

import android.app.Activity;
import android.app.Application;
import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaPlayer;
import android.net.Uri;
import android.os.Bundle;
import android.view.Surface;
import dev.rustui.Closure;
import java.io.File;
import java.io.IOException;

/** Plays a film or a sound, with a screen or without. All of it is for the UI thread, except to ask for the time. */
final class Player implements Application.ActivityLifecycleCallbacks {
    /** Shows what a player does. */
    interface Watcher {
        void changed();
    }

    private final Activity activity;
    private final Closure playing;
    private final MediaPlayer media = new MediaPlayer();
    private final AudioManager audio;
    private final AudioFocusRequest focus;
    private volatile boolean prepared;
    private boolean released, failed, wanted, waiting, atEnd;
    private int seek = -1;
    private Surface surface;
    private Watcher watcher;

    /** Loads from an address, or from a file. The closure gets whether it plays, or will once enough is loaded. */
    Player(Activity activity, String address, Closure playing) {
        this.activity = activity;
        this.playing = playing;
        audio = activity.getSystemService(AudioManager.class);
        AudioAttributes kind = new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build();
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(kind).setOnAudioFocusChangeListener(change -> {
            if (change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                pause();
            }
        }).build();
        media.setAudioAttributes(kind);
        media.setOnPreparedListener(m -> {
            prepared = true;
            m.seekTo(Math.max(seek, 0), MediaPlayer.SEEK_CLOSEST);
            if (wanted) {
                m.start();
            }
            tell();
        });
        media.setOnCompletionListener(m -> {
            wanted = false;
            atEnd = true;
            tell();
        });
        media.setOnInfoListener((m, what, more) -> {
            waiting = what == MediaPlayer.MEDIA_INFO_BUFFERING_START || waiting && what != MediaPlayer.MEDIA_INFO_BUFFERING_END;
            tell();
            return false;
        });
        media.setOnVideoSizeChangedListener((m, width, height) -> tell());
        media.setOnErrorListener((m, what, more) -> {
            fail("error " + what + ", " + more);
            return true;
        });
        activity.getApplication().registerActivityLifecycleCallbacks(this);
        try {
            media.setDataSource((Context) activity, address.contains("://") ? Uri.parse(address) : Uri.fromFile(new File(address)));
            media.prepareAsync();
        } catch (IOException | RuntimeException e) {
            fail(e.toString());
        }
    }

    private void fail(String why) {
        System.err.println("rustui: this film cannot be played: " + why);
        failed = true;
        prepared = false;
        wanted = false;
        tell();
    }

    private void tell() {
        playing.call("playing", wanted);
        if (watcher != null) {
            watcher.changed();
        }
    }

    void play() {
        if (failed || released) {
            return;
        }
        wanted = true;
        atEnd = false;
        audio.requestAudioFocus(focus);
        if (prepared) {
            media.start();
        }
        tell();
    }

    void pause() {
        if (!wanted) {
            return;
        }
        wanted = false;
        audio.abandonAudioFocusRequest(focus);
        if (prepared) {
            media.pause();
        }
        tell();
    }

    void seek(double seconds) {
        seek = (int) Math.min(Integer.MAX_VALUE, Math.max(0, seconds * 1000));
        if (prepared && !released) {
            atEnd = false;
            media.seekTo(seek, MediaPlayer.SEEK_CLOSEST);
        }
    }

    void setMuted(boolean muted) {
        if (!released) {
            media.setVolume(muted ? 0 : 1, muted ? 0 : 1);
        }
    }

    /** In seconds, from any thread. */
    double time() {
        try {
            return prepared ? media.getCurrentPosition() / 1000.0 : 0;
        } catch (IllegalStateException e) {
            return 0;
        }
    }

    /** In seconds, from any thread; -1 if it is not known, or if this has no end. */
    double length() {
        try {
            int length = prepared ? media.getDuration() : -1;
            return length <= 0 ? -1 : length / 1000.0;
        } catch (IllegalStateException e) {
            return -1;
        }
    }

    void release() {
        released = true;
        wanted = false;
        prepared = false;
        activity.getApplication().unregisterActivityLifecycleCallbacks(this);
        audio.abandonAudioFocusRequest(focus);
        media.release();
        if (surface != null) {
            surface.release();
        }
    }

    boolean isPlaying() {
        return wanted;
    }

    boolean hasFailed() {
        return failed;
    }

    boolean isLoading() {
        return !failed && (!prepared || waiting);
    }

    int width() {
        return prepared ? media.getVideoWidth() : 0;
    }

    int height() {
        return prepared ? media.getVideoHeight() : 0;
    }

    /** Shows the film on a surface, which now belongs to this, and tells somebody what happens. */
    void show(Surface on, Watcher watcher) {
        if (released) {
            on.release();
            return;
        }
        this.watcher = watcher;
        media.setSurface(on);
        if (surface != null) {
            surface.release();
        }
        surface = on;
        if (prepared && !wanted && !atEnd) {
            media.seekTo(media.getCurrentPosition(), MediaPlayer.SEEK_CLOSEST);
        }
        watcher.changed();
    }

    /** Goes on without a screen, unless another one has taken over. */
    void hide(Watcher watcher) {
        if (this.watcher != watcher || released) {
            return;
        }
        this.watcher = null;
        media.setSurface(null);
        surface.release();
        surface = null;
    }

    /** Films stop when the user leaves the app, as on iOS. */
    @Override
    public void onActivityStopped(Activity activity) {
        pause();
    }

    @Override
    public void onActivityCreated(Activity activity, Bundle state) {}

    @Override
    public void onActivityStarted(Activity activity) {}

    @Override
    public void onActivityResumed(Activity activity) {}

    @Override
    public void onActivityPaused(Activity activity) {}

    @Override
    public void onActivitySaveInstanceState(Activity activity, Bundle state) {}

    @Override
    public void onActivityDestroyed(Activity activity) {}
}
