package dev.rustui;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.ColorSpace;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.net.http.HttpResponseCache;
import android.os.Build;
import android.provider.Settings;
import android.view.HapticFeedbackConstants;
import android.view.View;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.net.UnknownHostException;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

/** Small things that Rust asks of Android. */
final class Services {
    private static final int OTHER = 0, BAD_URL = 1, OFFLINE = 2, TIMED_OUT = 3;
    private static final long CACHE_SIZE = 256L << 20;
    private static final ExecutorService LOADING = Executors.newFixedThreadPool(6);

    private Services() {}

    /** Opens an address in the browser or the app that handles it. */
    static void open(Activity activity, String address) {
        Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(address));
        if (address.startsWith("app-settings:")) {
            intent = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", activity.getPackageName(), null));
        }
        try {
            activity.startActivity(intent);
        } catch (ActivityNotFoundException e) {
            System.err.println("rustui: no app opens " + address);
        }
    }

    /** Shows the system's sheet for sharing words and files. */
    static void share(Activity activity, String text, String[] files) {
        ArrayList<Uri> addresses = new ArrayList<>();
        String type = null;
        for (String file : files) {
            Uri address = SharedFiles.address(activity, new File(file));
            String own = SharedFiles.type(file);
            type = type == null || type.equals(own) ? own : "*/*";
            addresses.add(address);
        }
        Intent intent = new Intent(addresses.size() > 1 ? Intent.ACTION_SEND_MULTIPLE : Intent.ACTION_SEND);
        intent.setType(type == null ? "text/plain" : type);
        if (!text.isEmpty()) {
            intent.putExtra(Intent.EXTRA_TEXT, text);
        }
        if (addresses.size() == 1) {
            intent.putExtra(Intent.EXTRA_STREAM, addresses.get(0));
        } else if (addresses.size() > 1) {
            intent.putParcelableArrayListExtra(Intent.EXTRA_STREAM, addresses);
        }
        if (!addresses.isEmpty()) {
            ClipData clip = ClipData.newRawUri("", addresses.get(0));
            for (int i = 1; i < addresses.size(); i++) {
                clip.addItem(new ClipData.Item(addresses.get(i)));
            }
            intent.setClipData(clip);
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        }
        activity.startActivity(Intent.createChooser(intent, null));
    }

    private static ClipboardManager clipboard(Context context) {
        return context.getSystemService(ClipboardManager.class);
    }

    static void copy(Context context, String text) {
        clipboard(context).setPrimaryClip(ClipData.newPlainText("", text));
    }

    static String paste(Context context) {
        ClipData clip = clipboard(context).getPrimaryClip();
        return clip == null || clip.getItemCount() == 0 ? null : String.valueOf(clip.getItemAt(0).coerceToText(context));
    }

    static boolean hasText(Context context) {
        ClipDescription what = clipboard(context).getPrimaryClipDescription();
        return what != null && what.hasMimeType("text/*");
    }

    /** Lets the user feel something. The numbers are those of {@code services.rs}. */
    static void feel(View view, int what) {
        int constant;
        switch (what) {
            case 0:
                constant = Build.VERSION.SDK_INT >= 30 ? HapticFeedbackConstants.CONFIRM : HapticFeedbackConstants.VIRTUAL_KEY;
                break;
            case 1:
                constant = Build.VERSION.SDK_INT >= 30 ? HapticFeedbackConstants.REJECT : HapticFeedbackConstants.LONG_PRESS;
                break;
            case 2:
                constant = Build.VERSION.SDK_INT >= 34 ? HapticFeedbackConstants.SEGMENT_TICK : HapticFeedbackConstants.CLOCK_TICK;
                break;
            case 3:
                constant = HapticFeedbackConstants.KEYBOARD_TAP;
                break;
            case 4:
                constant = HapticFeedbackConstants.CONTEXT_CLICK;
                break;
            default:
                constant = HapticFeedbackConstants.LONG_PRESS;
        }
        view.performHapticFeedback(constant);
    }

    /**
     * Loads what is at an address, on another thread. The closure gets {@code (kind, message)} if that fails, and otherwise
     * {@code (status, address, headers, data)}, where names and values of headers take turns.
     */
    static Future<?> fetch(Context context, String address, String method, String[] headers, byte[] body, int timeout, String cache, Closure done) {
        if (HttpResponseCache.getInstalled() == null) {
            try {
                HttpResponseCache.install(new File(context.getCacheDir(), "http"), CACHE_SIZE);
            } catch (IOException e) {
                System.err.println("rustui: answers are not kept: " + e);
            }
        }
        return LOADING.submit(() -> {
            HttpURLConnection connection = null;
            try {
                connection = (HttpURLConnection) new URL(address).openConnection();
                connection.setConnectTimeout(timeout);
                connection.setReadTimeout(timeout);
                connection.setRequestMethod(method);
                if (!cache.isEmpty()) {
                    connection.addRequestProperty("Cache-Control", cache);
                }
                for (int i = 0; i + 1 < headers.length; i += 2) {
                    connection.addRequestProperty(headers[i], headers[i + 1]);
                }
                if (body != null) {
                    connection.setDoOutput(true);
                    connection.setFixedLengthStreamingMode(body.length);
                    try (OutputStream out = connection.getOutputStream()) {
                        out.write(body);
                    }
                }
                int status = connection.getResponseCode();
                InputStream in = status >= 400 ? connection.getErrorStream() : connection.getInputStream();
                byte[] data = in == null ? new byte[0] : read(in);
                ArrayList<String> fields = new ArrayList<>();
                for (Map.Entry<String, List<String>> field : connection.getHeaderFields().entrySet()) {
                    if (field.getKey() != null) {
                        fields.add(field.getKey());
                        fields.add(String.join(", ", field.getValue()));
                    }
                }
                done.call("answer", status, connection.getURL().toString(), fields.toArray(new String[0]), data);
            } catch (java.net.MalformedURLException | ClassCastException | IllegalArgumentException e) {
                done.call("failed", BAD_URL, String.valueOf(e.getMessage()));
            } catch (SocketTimeoutException e) {
                done.call("failed", TIMED_OUT, String.valueOf(e.getMessage()));
            } catch (UnknownHostException | java.net.ConnectException e) {
                done.call("failed", OFFLINE, String.valueOf(e.getMessage()));
            } catch (IOException | RuntimeException e) {
                done.call("failed", OTHER, String.valueOf(e));
            } finally {
                if (connection != null) {
                    connection.disconnect();
                }
            }
        });
    }

    private static byte[] read(InputStream in) throws IOException {
        try (InputStream from = in) {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] part = new byte[1 << 16];
            for (int count = from.read(part); count >= 0; count = from.read(part)) {
                all.write(part, 0, count);
            }
            return all.toByteArray();
        }
    }

    /**
     * Unpacks a picture that Android knows, no larger than {@code limit} on either side. Returns the natural width and
     * height, those of the pixels, and then the pixels as RGBA; or null.
     */
    static Object[] decode(byte[] file, int limit) throws IOException {
        if (Build.VERSION.SDK_INT < 28) {
            return null;
        }
        int[] sizes = new int[4];
        Bitmap picture = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(file)), (decoder, info, source) -> {
            int width = info.getSize().getWidth(), height = info.getSize().getHeight();
            sizes[0] = width;
            sizes[1] = height;
            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
            int longer = Math.max(width, height);
            if (longer > limit) {
                decoder.setTargetSize(Math.max(1, Math.round((float) width * limit / longer)), Math.max(1, Math.round((float) height * limit / longer)));
            }
        });
        sizes[2] = picture.getWidth();
        sizes[3] = picture.getHeight();
        ByteBuffer pixels = ByteBuffer.allocate(picture.getByteCount());
        picture.copyPixelsToBuffer(pixels);
        picture.recycle();
        return new Object[] {sizes, pixels.array()};
    }
}
