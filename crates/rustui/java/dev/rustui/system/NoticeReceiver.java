package dev.rustui.system;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Runs when a notification is due, when the user taps a button of one, and when the system has forgotten what is due. */
public final class NoticeReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        String action = String.valueOf(intent.getAction());
        switch (action) {
            case Notices.DUE:
                Notices.show(context, intent.getData().getLastPathSegment());
                break;
            case Notices.ANSWER:
                Notices.answered(context, intent);
                break;
            default:
                Notices.planAgain(context, action.equals(Intent.ACTION_TIME_CHANGED) || action.equals(Intent.ACTION_TIMEZONE_CHANGED));
        }
    }
}
