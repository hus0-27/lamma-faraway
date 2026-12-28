package faraway.lamma;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/**
 * The hour of tonight's film. Android wakes the phone for it, also when nothing of Lamma runs
 * any more. Only set once our own copy is here.
 * shortcut: Android forgets it when the phone restarts, until Lamma is opened; listen for the restart if that happens to people.
 */
public class Hour extends BroadcastReceiver {
    /** Any thread. `at` 0: no hour any more. */
    static void set(Context app, String from, String title, String words, String missed, long at) {
        AlarmManager alarms = app.getSystemService(AlarmManager.class);
        Intent it = new Intent(app, Hour.class).putExtra("from", from).putExtra("title", title).putExtra("words", words).putExtra("missed", missed).putExtra("asked", true);
        PendingIntent ring = PendingIntent.getBroadcast(app, 0, it, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        if (at == 0) alarms.cancel(ring);
        else if (Build.VERSION.SDK_INT < 31 || alarms.canScheduleExactAlarms()) alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, ring);
        // Android may take a few minutes more.
        else alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, ring);
    }

    @Override public void onReceive(Context context, Intent it) {
        // An hour kept by a Lamma from before 0.4.2, which locked Tonight: Android holds on to it over an update.
        if (!it.getBooleanExtra("asked", false)) return;
        // Still running: it rings by itself, and knows whether the evening is still on.
        if (Native.window != null && !RoomService.isAway() || WaitService.hour() || RoomService.soon()) {
            Native.wake();
            return;
        }
        Invitation.ring(context.getApplicationContext(), new Invitation(it.getStringExtra("from"), it.getStringExtra("title"), it.getStringExtra("words"), it.getStringExtra("missed"), true));
    }
}
