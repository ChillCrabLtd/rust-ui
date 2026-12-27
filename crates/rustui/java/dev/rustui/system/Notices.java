package dev.rustui.system;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.RemoteInput;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffXfermode;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.service.notification.StatusBarNotification;
import dev.rustui.Closure;
import dev.rustui.RustUIActivity;
import java.time.Instant;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Notifications, now and later.
 *
 * <p>Those that are to come are written down, as the app may not run any more then, and Android forgets alarms when the
 * device restarts. So nothing here needs Rust, except to tell it what the user did.
 */
final class Notices {
    static final String DUE = "dev.rustui.notice.DUE", ANSWER = "dev.rustui.notice.ANSWER";
    /** The numbers of {@code notifications.rs}. */
    private static final int NOW = 0, DATE = 2;

    private static final String STORE = "dev.rustui.notices";
    /** What keys in the store begin with. */
    private static final String REQUEST = "request:", CATEGORY = "category:";
    private static final String ANSWERS = "answers", TOKEN = "token";
    /** What intents carry. */
    private static final String NOTICE = "dev.rustui.notice", BUTTON = "dev.rustui.button", TYPED = "dev.rustui.typed";
    private static final String LOUD = "dev.rustui.loud", QUIET = "dev.rustui.quiet";
    private static final int ICON_SIZE = 96;
    private static final long SENDING = 500;

    private static Closure closure;
    private static boolean showsInFront;
    /** Alarms that are only for this process, which come to the second. */
    private static final Map<String, AlarmManager.OnAlarmListener> LISTENERS = new HashMap<>();

    private Notices() {}

    private static SharedPreferences store(Context context) {
        return context.getSharedPreferences(STORE, Context.MODE_PRIVATE);
    }

    private static NotificationManager manager(Context context) {
        return context.getSystemService(NotificationManager.class);
    }

    static boolean areAllowed(Context context) {
        return manager(context).areNotificationsEnabled();
    }

    /** Hands what the user does to a closure, beginning with what they did while the app was not running. */
    static synchronized void follow(Context context, Closure closure) throws JSONException {
        Notices.closure = closure;
        JSONArray missed = new JSONArray(store(context).getString(ANSWERS, "[]"));
        store(context).edit().remove(ANSWERS).apply();
        for (int i = 0; i < missed.length(); i++) {
            closure.call("answer", (Object) strings(missed.getJSONArray(i)));
        }
    }

    static void showInFront(boolean on) {
        showsInFront = on;
    }

    /**
     * Shows a notification, or plans it.
     *
     * @param words the name, the title, the subtitle, the text, the thread and the category
     * @param info names and values, which take turns
     * @param badge -1 for none
     */
    static synchronized void add(Context context, String[] words, String url, String[] info, int badge, boolean sound, int kind, long millis, int[] parts,
            boolean repeats) throws JSONException {
        if (!areAllowed(context)) {
            throw new IllegalStateException("Notifications are not allowed for this app");
        }
        JSONObject request = new JSONObject().put("id", words[0]).put("title", words[1]).put("subtitle", words[2]).put("body", words[3])
                .put("thread", words[4]).put("category", words[5]).putOpt("url", url).put("info", new JSONArray(info)).put("badge", badge)
                .put("sound", sound).put("kind", kind).put("millis", millis).put("parts", new JSONArray(parts)).put("repeats", repeats);
        remove(context, words[0]);
        if (kind == NOW) {
            show(context, request);
        } else if (!plan(context, request, System.currentTimeMillis())) {
            throw new IllegalArgumentException("That time does not come");
        }
    }

    /** Writes down when a notification is due, and sets an alarm. False if that is never. */
    private static boolean plan(Context context, JSONObject request, long after) throws JSONException {
        long due = after + request.getLong("millis");
        if (request.getInt("kind") == DATE) {
            JSONArray parts = request.getJSONArray("parts");
            int[] wanted = new int[parts.length()];
            for (int i = 0; i < wanted.length; i++) {
                wanted[i] = parts.getInt(i);
            }
            ZoneId zone = ZoneId.systemDefault();
            LocalDateTime next = Moments.next(LocalDateTime.ofInstant(Instant.ofEpochMilli(after), zone), wanted);
            if (next == null) {
                return false;
            }
            due = next.atZone(zone).toInstant().toEpochMilli();
        }
        request.put("due", due);
        store(context).edit().putString(REQUEST + request.getString("id"), request.toString()).apply();
        alarm(context, request.getString("id"), due);
        return true;
    }

    /**
     * Android only wakes apps to the minute that may use exact alarms. While the app is running it can do without that, so
     * there is one alarm for each case, and what comes second finds nothing to do.
     */
    private static void alarm(Context context, String id, long due) {
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        PendingIntent wake = wake(context, id);
        if (Build.VERSION.SDK_INT < 31 || alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, due, wake);
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, due, wake);
        }
        Context app = context.getApplicationContext();
        AlarmManager.OnAlarmListener listener = () -> show(app, id);
        AlarmManager.OnAlarmListener old = LISTENERS.put(id, listener);
        if (old != null) {
            alarms.cancel(old);
        }
        alarms.setExact(AlarmManager.RTC_WAKEUP, due, NOTICE, listener, new Handler(Looper.getMainLooper()));
    }

    private static PendingIntent wake(Context context, String id) {
        Intent intent = new Intent(DUE, address(id, "")).setClass(context, NoticeReceiver.class);
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** Tells the intents of notifications and buttons apart. */
    private static Uri address(String id, String button) {
        return new Uri.Builder().scheme("rustui-notice").authority("button").appendQueryParameter("is", button).appendPath(id).build();
    }

    /** Sets the alarms again, which the system forgets when it restarts, and which mean another moment when the clock is set. */
    static synchronized void planAgain(Context context, boolean clock) {
        for (Object value : store(context).getAll().entrySet().stream().filter(e -> e.getKey().startsWith(REQUEST)).map(Map.Entry::getValue).toArray()) {
            try {
                JSONObject request = new JSONObject((String) value);
                if (clock && request.getInt("kind") == DATE) {
                    plan(context, request, System.currentTimeMillis());
                } else {
                    alarm(context, request.getString("id"), request.getLong("due"));
                }
            } catch (JSONException e) {
                System.err.println("rustui: a notification is lost: " + e);
            }
        }
    }

    static synchronized String[] pending(Context context) {
        return store(context).getAll().keySet().stream().filter(k -> k.startsWith(REQUEST)).map(k -> k.substring(REQUEST.length())).sorted()
                .toArray(String[]::new);
    }

    static synchronized void remove(Context context, String id) {
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        alarms.cancel(wake(context, id));
        AlarmManager.OnAlarmListener listener = LISTENERS.remove(id);
        if (listener != null) {
            alarms.cancel(listener);
        }
        store(context).edit().remove(REQUEST + id).apply();
    }

    static synchronized void removeAll(Context context) {
        for (String id : pending(context)) {
            remove(context, id);
        }
    }

    static void removeShown(Context context) {
        manager(context).cancelAll();
    }

    /**
     * Remembers the buttons for each kind of notification.
     *
     * @param actions for each button its category, its name, its title, what a field for an answer shows or null, and what of
     *     "opens" and "destructive" it is
     */
    static synchronized void setCategories(Context context, String[][] actions) throws JSONException {
        SharedPreferences.Editor edit = store(context).edit();
        store(context).getAll().keySet().stream().filter(k -> k.startsWith(CATEGORY)).forEach(edit::remove);
        Map<String, JSONArray> all = new HashMap<>();
        for (String[] action : actions) {
            all.computeIfAbsent(action[0], c -> new JSONArray()).put(new JSONArray(action));
        }
        all.forEach((category, buttons) -> edit.putString(CATEGORY + category, buttons.toString()));
        edit.apply();
    }

    /** Shows a notification that is due, unless that has happened already. */
    static synchronized void show(Context context, String id) {
        String written = store(context).getString(REQUEST + id, null);
        if (written == null) {
            return;
        }
        try {
            JSONObject request = new JSONObject(written);
            long now = System.currentTimeMillis(), due = request.getLong("due");
            if (due > now) {
                return;
            }
            remove(context, id);
            if (request.getBoolean("repeats")) {
                plan(context, request, now);
            }
            show(context, request);
        } catch (JSONException e) {
            System.err.println("rustui: a notification is lost: " + e);
        }
    }

    private static void show(Context context, JSONObject request) throws JSONException {
        if (RustUIActivity.isInFront() && !showsInFront) {
            return;
        }
        NotificationManager manager = manager(context);
        String channel = request.getBoolean("sound") ? LOUD : QUIET;
        NotificationChannel loud = new NotificationChannel(LOUD, "Notifications", NotificationManager.IMPORTANCE_HIGH);
        NotificationChannel quiet = new NotificationChannel(QUIET, "Notifications without a sound", NotificationManager.IMPORTANCE_HIGH);
        quiet.setSound(null, null);
        manager.createNotificationChannel(loud);
        manager.createNotificationChannel(quiet);

        String id = request.getString("id"), body = request.getString("body"), thread = request.getString("thread");
        Icon icon = icon(context);
        Notification.Builder notice = new Notification.Builder(context, channel).setSmallIcon(icon).setContentTitle(request.getString("title"))
                .setContentText(body).setStyle(new Notification.BigTextStyle().bigText(body)).setAutoCancel(true).setShowWhen(true)
                .setContentIntent(PendingIntent.getActivity(context, 0, answer(context, request, ""), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        if (!request.getString("subtitle").isEmpty()) {
            notice.setSubText(request.getString("subtitle"));
        }
        if (request.getInt("badge") >= 0) {
            notice.setNumber(request.getInt("badge"));
        }
        JSONArray buttons = new JSONArray(store(context).getString(CATEGORY + request.getString("category"), "[]"));
        for (int i = 0; i < buttons.length(); i++) {
            notice.addAction(button(context, request, buttons.getJSONArray(i)));
        }
        if (!thread.isEmpty()) {
            notice.setGroup(thread).setGroupAlertBehavior(Notification.GROUP_ALERT_CHILDREN);
            Notification.Builder all = new Notification.Builder(context, channel).setSmallIcon(icon).setGroup(thread).setGroupSummary(true)
                    .setGroupAlertBehavior(Notification.GROUP_ALERT_CHILDREN).setAutoCancel(true);
            manager.notify(thread, 1, all.build());
        }
        manager.notify(id, 0, notice.build());
    }

    private static Notification.Action button(Context context, JSONObject request, JSONArray button) throws JSONException {
        String name = button.getString(1), title = button.getString(2), flags = button.getString(4);
        Intent intent = answer(context, request, name);
        int how = PendingIntent.FLAG_UPDATE_CURRENT;
        how |= button.isNull(3) ? PendingIntent.FLAG_IMMUTABLE : Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0;
        PendingIntent tapped = flags.contains("opens") ? PendingIntent.getActivity(context, 0, intent, how)
                : PendingIntent.getBroadcast(context, 0, intent.setClass(context, NoticeReceiver.class), how);
        Notification.Action.Builder made = new Notification.Action.Builder(null, title, tapped);
        if (!button.isNull(3)) {
            made.addRemoteInput(new RemoteInput.Builder(TYPED).setLabel(button.getString(3)).build());
        }
        if (Build.VERSION.SDK_INT >= 28 && flags.contains("destructive")) {
            made.setSemanticAction(Notification.Action.SEMANTIC_ACTION_DELETE);
        }
        return made.build();
    }

    /** What a tap sends, with a token, as any app can send an intent to the activity. */
    private static Intent answer(Context context, JSONObject request, String button) throws JSONException {
        String token = store(context).getString(TOKEN, null);
        if (token == null) {
            token = UUID.randomUUID().toString();
            store(context).edit().putString(TOKEN, token).apply();
        }
        return new Intent(ANSWER, address(request.getString("id"), button)).setClass(context, RustUIActivity.class).putExtra(NOTICE, request.toString())
                .putExtra(BUTTON, button).putExtra(TOKEN, token).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
    }

    /**
     * What the user did, if an intent says that: names and values that take turns, of "id", "url", "button" and "typed", and
     * those of the app with a plus sign before the name. Takes the notification away, as iOS does.
     */
    static String[] read(Context context, Intent intent) throws JSONException {
        String token = store(context).getString(TOKEN, null);
        if (intent == null || !ANSWER.equals(intent.getAction()) || token == null || !token.equals(intent.getStringExtra(TOKEN))) {
            return null;
        }
        JSONObject request = new JSONObject(intent.getStringExtra(NOTICE));
        ArrayList<String> all = new ArrayList<>();
        String id = request.getString("id");
        add(all, "id", id);
        if (request.has("url")) {
            add(all, "url", request.getString("url"));
        }
        if (!intent.getStringExtra(BUTTON).isEmpty()) {
            add(all, "button", intent.getStringExtra(BUTTON));
        }
        android.os.Bundle typed = RemoteInput.getResultsFromIntent(intent);
        if (typed != null) {
            add(all, "typed", String.valueOf(typed.getCharSequence(TYPED)));
        }
        JSONArray info = request.getJSONArray("info");
        for (int i = 0; i + 1 < info.length(); i += 2) {
            add(all, "+" + info.getString(i), info.getString(i + 1));
        }
        takeAway(context, id, request.getString("thread"), typed != null);
        return all.toArray(new String[0]);
    }

    private static void add(ArrayList<String> all, String name, String value) {
        all.add(name);
        all.add(value);
    }

    /**
     * Takes a notification away. Android keeps one that was answered in, and only lets go of it after something newer has
     * taken its place, which here is the same one for a moment.
     */
    private static void takeAway(Context context, String id, String thread, boolean typed) {
        NotificationManager manager = manager(context);
        int left = 0;
        for (StatusBarNotification shown : manager.getActiveNotifications()) {
            boolean own = shown.getId() == 0 && id.equals(shown.getTag());
            if (own && typed) {
                Notification.Builder same = Notification.Builder.recoverBuilder(context, shown.getNotification());
                Notification newer = same.setOnlyAlertOnce(true).build();
                Handler handler = new Handler(Looper.getMainLooper());
                handler.postDelayed(() -> manager.notify(id, 0, newer), SENDING);
                handler.postDelayed(() -> manager.cancel(id, 0), 2 * SENDING);
            }
            left += !own && shown.getId() == 0 && thread.equals(shown.getNotification().getGroup()) ? 1 : 0;
        }
        manager.cancel(id, 0);
        if (left == 0 && !thread.isEmpty()) {
            manager.cancel(thread, 1);
        }
    }

    /** Tells Rust what the user did, now or when it runs again. */
    static synchronized void answered(Context context, Intent intent) {
        try {
            String[] answer = read(context, intent);
            if (answer != null && closure != null) {
                closure.call("answer", (Object) answer);
            } else if (answer != null) {
                JSONArray missed = new JSONArray(store(context).getString(ANSWERS, "[]"));
                store(context).edit().putString(ANSWERS, missed.put(new JSONArray(answer)).toString()).apply();
            }
        } catch (JSONException e) {
            System.err.println("rustui: an answer is lost: " + e);
        }
    }

    private static String[] strings(JSONArray all) throws JSONException {
        String[] texts = new String[all.length()];
        for (int i = 0; i < texts.length; i++) {
            texts[i] = all.getString(i);
        }
        return texts;
    }

    /** Android shows only the shape of this icon, so it is the first letter of the app's name in a circle. */
    private static Icon icon(Context context) {
        String name = String.valueOf(context.getApplicationInfo().loadLabel(context.getPackageManager()));
        String letter = name.isEmpty() ? "" : name.substring(0, name.offsetByCodePoints(0, 1)).toUpperCase();
        Bitmap picture = Bitmap.createBitmap(ICON_SIZE, ICON_SIZE, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(picture);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(Color.WHITE);
        float middle = ICON_SIZE / 2f;
        canvas.drawCircle(middle, middle, middle, paint);
        paint.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.CLEAR));
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setFakeBoldText(true);
        paint.setTextSize(ICON_SIZE * 0.68f);
        canvas.drawText(letter, middle, middle - (paint.ascent() + paint.descent()) / 2, paint);
        return Icon.createWithBitmap(picture);
    }
}
