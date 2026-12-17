package faraway.lamma;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.Log;

/**
 * Off the screen and outside a room, Android would put Lamma to sleep within seconds, and no
 * invitation could reach it. This keeps it awake, with a quiet notification that says so. It
 * ends when Lamma is opened, swiped away or told to go offline, and never starts for someone
 * who hides from friends ("Friends see when I'm online") or has none yet.
 */
public class WaitService extends Service {
    private static final String CHANNEL = "waiting";
    private static final int CARD = 3;

    private static final Handler main = new Handler(Looper.getMainLooper());
    static volatile WaitService running;
    /** Friends could ask us over now. */
    private static boolean reachable;
    /** Told to go offline, or swiped away: not again until Lamma is opened. */
    private static boolean enough;

    /** Any thread, from Rust. */
    static void reachable(Context app, boolean now) {
        main.post(() -> {
            reachable = now;
            if (now && Native.window != null) Native.window.askToNotify();
            check(app);
        });
    }

    /** Main thread: Lamma left the screen, or is back on it. */
    static void away(Context app, boolean now) {
        if (!now) enough = false;
        check(app);
    }

    /** Main thread. */
    static void offline() {
        enough = true;
        if (running != null) running.stopSelf();
    }

    private static void check(Context app) {
        boolean want = reachable && !enough && RoomService.isAway() && app.getSystemService(NotificationManager.class).areNotificationsEnabled();
        if (!want && running != null) running.stopSelf();
        if (!want || running != null) return;
        try {
            app.startForegroundService(new Intent(app, WaitService.class));
        } catch (RuntimeException e) {
            Log.w("Lamma", "friends cannot reach Lamma in the background: " + e.getClass().getSimpleName());
        }
    }

    @Override public void onCreate() {
        super.onCreate();
        running = this;
        NotificationChannel channel = new NotificationChannel(CHANNEL, "Waiting for friends", NotificationManager.IMPORTANCE_LOW);
        channel.setDescription("Shows that friends can ask you over while Lamma is closed");
        channel.setShowBadge(false);
        getSystemService(NotificationManager.class).createNotificationChannel(channel);
        Intent open = new Intent(this, MainActivity.class).setAction(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        Intent stop = new Intent(this, WaitService.class).putExtra("offline", true);
        Notification card = new Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notice)
            .setContentTitle("Friends can ask you over")
            .setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
            .addAction(new Notification.Action.Builder((Icon) null, "Go offline", PendingIntent.getService(this, 0, stop, PendingIntent.FLAG_IMMUTABLE)).build())
            .setShowWhen(false)
            .setOngoing(true)
            .build();
        try {
            if (Build.VERSION.SDK_INT >= 34) startForeground(CARD, card, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(CARD, card);
        } catch (RuntimeException e) {
            Log.w("Lamma", "friends cannot reach Lamma in the background: " + e.getClass().getSimpleName());
        }
        RoomService.soon();
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        if (intent != null && intent.getBooleanExtra("offline", false)) offline();
        // Back on the screen before this had begun.
        else if (!RoomService.isAway()) stopSelf();
        return START_NOT_STICKY;
    }

    @Override public void onTaskRemoved(Intent root) { offline(); }

    @Override public void onDestroy() {
        running = null;
        super.onDestroy();
        // Left again while this one was ending.
        check(getApplicationContext());
    }

    @Override public IBinder onBind(Intent intent) { return null; }
}
