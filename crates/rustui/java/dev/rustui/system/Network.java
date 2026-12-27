package dev.rustui.system;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;
import dev.rustui.Closure;

/** Tells Rust what the device is connected with, whenever that changes. */
final class Network extends ConnectivityManager.NetworkCallback {
    private static final int OTHER = 0, WIFI = 1, CELLULAR = 2, WIRED = 3;

    private final ConnectivityManager manager;
    private final Closure changed;
    private android.net.Network network;
    private NetworkCapabilities now;

    private Network(ConnectivityManager manager, Closure changed) {
        this.manager = manager;
        this.changed = changed;
    }

    /** The closure gets whether there is a network, what kind, whether it costs money, and whether the user wants to save data. */
    static void follow(Context context, Closure changed) {
        ConnectivityManager manager = context.getSystemService(ConnectivityManager.class);
        Network own = new Network(manager, changed);
        own.now = manager.getNetworkCapabilities(manager.getActiveNetwork());
        own.tell();
        manager.registerDefaultNetworkCallback(own);
        context.getApplicationContext().registerReceiver(new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent intent) {
                own.tell();
            }
        }, new IntentFilter(ConnectivityManager.ACTION_RESTRICT_BACKGROUND_CHANGED));
    }

    private synchronized void tell() {
        boolean online = now != null && now.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET);
        int kind = OTHER;
        if (online) {
            kind = now.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ? WIFI
                    : now.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) ? CELLULAR
                    : now.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) ? WIRED : OTHER;
        }
        boolean costs = online && !now.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED);
        boolean saves = manager.getRestrictBackgroundStatus() == ConnectivityManager.RESTRICT_BACKGROUND_STATUS_ENABLED;
        changed.call("changed", online, kind, costs, saves);
    }

    @Override
    public synchronized void onCapabilitiesChanged(android.net.Network network, NetworkCapabilities now) {
        this.network = network;
        this.now = now;
        tell();
    }

    @Override
    public synchronized void onLost(android.net.Network network) {
        if (this.network == null || network.equals(this.network)) {
            now = null;
            tell();
        }
    }
}
