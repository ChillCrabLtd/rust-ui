package dev.rustui.location;

import android.Manifest;
import android.annotation.TargetApi;
import android.content.Context;
import android.content.pm.PackageManager;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.location.LocationRequest;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import dev.rustui.Closure;
import java.util.function.Consumer;

/** Tells a closure where the device is: {@code found(double[])} or {@code failed(String)}. */
final class Places implements LocationListener {
    private static final long INTERVAL = 1000, PATIENCE = 20_000, RECENT = 600_000_000_000L;
    private static final String OFF = "Location is turned off in the settings of this device";
    private static final String UNKNOWN = "The place could not be found";

    private final Closure closure;

    private Places(Closure closure) {
        this.closure = closure;
    }

    private static LocationManager manager(Context context) {
        return context.getSystemService(LocationManager.class);
    }

    private static boolean isExact(Context context) {
        return context.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED;
    }

    /** The last place, unless it is old. Apps that may only know roughly get a new one every ten minutes. */
    private static Location recent(LocationManager manager, String provider) {
        Location last = manager.getLastKnownLocation(provider);
        return last != null && SystemClock.elapsedRealtimeNanos() - last.getElapsedRealtimeNanos() < RECENT ? last : null;
    }

    /** The best source that is on and that the app may use, or null. */
    private static String provider(Context context) {
        LocationManager manager = manager(context);
        boolean exact = isExact(context);
        String fused = Build.VERSION.SDK_INT >= 31 ? LocationManager.FUSED_PROVIDER : null;
        for (String each : new String[] {fused, exact ? LocationManager.GPS_PROVIDER : null, LocationManager.NETWORK_PROVIDER}) {
            if (each != null && manager.getAllProviders().contains(each) && manager.isProviderEnabled(each)) {
                return each;
            }
        }
        return null;
    }

    /** Asks for satellites too: without them, some devices find nothing. */
    @TargetApi(31)
    private static LocationRequest request(long interval) {
        return new LocationRequest.Builder(interval).setQuality(LocationRequest.QUALITY_HIGH_ACCURACY).setDurationMillis(interval == 0 ? PATIENCE : Long.MAX_VALUE)
                .build();
    }

    /** Finds the place once. What this returns stops looking for it. */
    @SuppressWarnings("deprecation")
    static Runnable once(Context context, Closure closure) {
        Places own = new Places(closure);
        String provider = provider(context);
        if (provider == null) {
            closure.call("failed", OFF);
            return () -> {};
        }
        LocationManager manager = manager(context);
        Location recent = isExact(context) ? null : recent(manager, provider);
        if (recent != null) {
            own.tell(recent);
            return () -> {};
        }
        Consumer<Location> found = place -> own.tell(place == null ? manager.getLastKnownLocation(provider) : place);
        if (Build.VERSION.SDK_INT >= 30) {
            CancellationSignal stop = new CancellationSignal();
            if (Build.VERSION.SDK_INT >= 31) {
                manager.getCurrentLocation(provider, request(0), stop, context.getMainExecutor(), found);
            } else {
                manager.getCurrentLocation(provider, stop, context.getMainExecutor(), found);
            }
            return stop::cancel;
        }
        Handler handler = new Handler(Looper.getMainLooper());
        manager.requestSingleUpdate(provider, own, Looper.getMainLooper());
        handler.postAtTime(() -> {
            manager.removeUpdates(own);
            found.accept(null);
        }, own, SystemClock.uptimeMillis() + PATIENCE);
        return () -> {
            handler.removeCallbacksAndMessages(own);
            manager.removeUpdates(own);
        };
    }

    /** Tells about each new place, until what this returns is run. */
    static Runnable follow(Context context, Closure closure) {
        Places own = new Places(closure);
        String provider = provider(context);
        if (provider == null) {
            closure.call("failed", OFF);
            return () -> {};
        }
        Location recent = recent(manager(context), provider);
        if (recent != null) {
            own.tell(recent);
        }
        if (Build.VERSION.SDK_INT >= 31) {
            manager(context).requestLocationUpdates(provider, request(INTERVAL), context.getMainExecutor(), own);
        } else {
            manager(context).requestLocationUpdates(provider, INTERVAL, 0, own, Looper.getMainLooper());
        }
        return () -> manager(context).removeUpdates(own);
    }

    private void tell(Location place) {
        if (place == null) {
            closure.call("failed", UNKNOWN);
            return;
        }
        closure.call("found", (Object) new double[] {
            place.getLatitude(), place.getLongitude(), place.getAccuracy(), place.hasAltitude() ? place.getAltitude() : Double.NaN,
            place.hasSpeed() ? place.getSpeed() : Double.NaN, place.hasBearing() ? place.getBearing() : Double.NaN,
        });
    }

    @Override
    public void onLocationChanged(Location place) {
        tell(place);
    }

    @Override
    public void onProviderDisabled(String provider) {
        closure.call("failed", OFF);
    }

    @Override
    public void onProviderEnabled(String provider) {}

    @Override
    public void onStatusChanged(String provider, int status, Bundle more) {}
}
