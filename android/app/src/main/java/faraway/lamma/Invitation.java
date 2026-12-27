package faraway.lamma;

import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.service.notification.StatusBarNotification;
import android.view.WindowManager;
import java.util.HashMap;
import java.util.Map;

/**
 * A friend asks us over while Lamma is off the screen: rings like a call. On a locked phone
 * Android opens Lamma on its invitation (rust/src/invite.rs); in use, it shows a notice to press.
 * One that nobody answers stays as a quiet notice, like a missed call, until Lamma is opened.
 *
 * @param from the friend's id, which names both notices
 * @param scene it may take the whole screen
 */
record Invitation(String from, String title, String words, String missed, boolean scene) {
    /** The friend's id, in what opens the window. */
    static final String FROM = "calling";
    private static final String RINGING = "invitations", MISSED = "missed";
    private static final int RING = 2, MISS = 4;
    /** As long as the invitation asks (`calling()` in core/src/session.rs). */
    private static final long LONG = 90_000;
    /** The window may stop and start again while Android lights the screen for it. */
    private static final long SETTLE = 1500;

    private static final Handler main = new Handler(Looper.getMainLooper());
    /** Rung for and not answered yet, by friend. Main thread, like all below. */
    private static final Map<String, Invitation> open = new HashMap<>();
    /** The one the window may show in front of the lock screen, for as long as it asks. */
    private static Invitation overLock;
    /** It did show there, so its ringing notice is gone. */
    private static boolean shown;

    /** Any thread. */
    static void ring(Context app, Invitation it) {
        main.post(() -> {
            // Somebody came back to Lamma meanwhile, and sees it there.
            if (!RoomService.isAway() && Native.window != null) return;
            NotificationManager notices = app.getSystemService(NotificationManager.class);
            NotificationChannel channel = new NotificationChannel(RINGING, "Invitations", NotificationManager.IMPORTANCE_HIGH);
            channel.setDescription("A friend asks you over to their room");
            notices.createNotificationChannel(channel);

            PendingIntent press = it.press(app);
            Notification.Builder n = it.notice(app, RINGING, it.title).setCategory(Notification.CATEGORY_CALL);
            if (it.scene) {
                n.setFullScreenIntent(press, true);
                overLock = it;
                shown = false;
                if (Native.window != null) lockScreen(Native.window);
            }
            open.put(it.from, it);
            notices.cancel(it.from, MISS);
            notices.notify(it.from, RING, n.build());
            main.postDelayed(() -> {
                // Still the same one, and not swiped away: that is an answer, too.
                if (open.get(it.from) == it && ringing(notices, it.from)) it.miss(app);
            }, LONG);
        });
    }

    private PendingIntent press(Context app) {
        Intent window = new Intent(app, MainActivity.class).putExtra(FROM, from).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(app, from.hashCode(), window, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private Notification.Builder notice(Context app, String channel, String title) {
        return new Notification.Builder(app, channel)
            .setSmallIcon(R.drawable.ic_notice)
            .setColor(0xFFFFB547)
            .setContentTitle(title)
            .setContentText(words)
            .setContentIntent(press(app))
            .setAutoCancel(true);
    }

    private static boolean ringing(NotificationManager notices, String from) {
        for (StatusBarNotification n : notices.getActiveNotifications()) if (n.getId() == RING && from.equals(n.getTag())) return true;
        return false;
    }

    /** Nobody answered: the ringing notice makes way for one that stays, without a sound. */
    private void miss(Context app) {
        open.remove(from);
        NotificationManager notices = app.getSystemService(NotificationManager.class);
        NotificationChannel channel = new NotificationChannel(MISSED, "Missed invitations", NotificationManager.IMPORTANCE_DEFAULT);
        channel.setDescription("A friend asked you over, and nobody answered");
        channel.setSound(null, null);
        channel.enableVibration(false);
        notices.createNotificationChannel(channel);
        notices.notify(from, MISS, notice(app, MISSED, missed).setCategory(Notification.CATEGORY_MISSED_CALL).setShowWhen(true).build());
        notices.cancel(from, RING);
    }

    private static boolean locked(Context app) { return app.getSystemService(KeyguardManager.class).isKeyguardLocked(); }

    /** Lamma is on the screen. Opened, it shows every invitation itself; in front of the lock screen only the one. */
    static void seen(Context app) {
        NotificationManager notices = app.getSystemService(NotificationManager.class);
        if (locked(app)) {
            if (overLock == null) return;
            shown = true;
            notices.cancel(overLock.from, RING);
            return;
        }
        open.clear();
        WaitService.seen(notices);
        for (StatusBarNotification n : notices.getActiveNotifications()) if (n.getId() == RING || n.getId() == MISS) notices.cancel(n.getTag(), n.getId());
    }

    /** Lamma left the screen. While it asks in front of the lock screen, that is the power button: nobody answered. */
    static void hidden() {
        Invitation it = overLock;
        if (it == null || !shown) return;
        main.postDelayed(() -> {
            if (overLock != it || !RoomService.isAway()) return;
            overLock = null;
            if (Native.window != null) lockScreen(Native.window);
            if (open.get(it.from) == it) it.miss(Native.app);
        }, SETTLE);
    }

    /** Lets this window in front of the lock screen while an invitation asks for it, and no longer. */
    static void lockScreen(MainActivity window) {
        boolean may = overLock != null;
        if (Build.VERSION.SDK_INT >= 27) {
            window.setShowWhenLocked(may);
            window.setTurnScreenOn(may);
        } else {
            int flags = WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON;
            if (may) window.getWindow().addFlags(flags);
            else window.getWindow().clearFlags(flags);
        }
    }

    /** Over: 0 not now, 1 join, 2 nobody answered. The room itself is only for whoever can unlock the phone. */
    static void over(MainActivity window, int how) {
        Invitation it = overLock;
        boolean locked = locked(window);
        Runnable lock = () -> {
            overLock = null;
            lockScreen(window);
            seen(window);
        };
        if (locked && it != null) {
            if (how == 2 && open.get(it.from) == it) it.miss(window);
            open.remove(it.from);
        }
        if (how != 1 || !locked) {
            lock.run();
            return;
        }
        window.getSystemService(KeyguardManager.class).requestDismissKeyguard(window, new KeyguardManager.KeyguardDismissCallback() {
            @Override public void onDismissSucceeded() { lock.run(); }
            @Override public void onDismissCancelled() { lock.run(); }
            @Override public void onDismissError() { lock.run(); }
        });
    }
}
